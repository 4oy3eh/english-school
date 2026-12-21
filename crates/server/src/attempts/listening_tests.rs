//! Tests of the listening state machine: which parts share a track, the
//! order of the tracks, plays, a stopped play and a failed track.

use serde_json::json;

use super::listening::{Phase, PlayerEvent, Progress, Refusal, Track, Turn, apply, tracks, turn};
use crate::exams::{content::Stimulus, papers::Paper};

/// A recording stimulus of `asset`.
fn audio(asset: &str) -> Result<Stimulus, serde_json::Error> {
    serde_json::from_value(json!({ "kind": "audio_asset", "asset_id": asset }))
}

/// A passage stimulus.
fn passage() -> Result<Stimulus, serde_json::Error> {
    serde_json::from_value(json!({ "kind": "passage_text", "text": "Listen." }))
}

/// A locked track of section `id` with `plays`.
fn locked(id: i64, plays: u8) -> Track {
    Track {
        section_id: id,
        section_ids: vec![id],
        asset_id: format!("{id}.mp3"),
        plays,
        locked: true,
    }
}

/// Track `index` after `events`, with the progress of every track kept.
fn play(
    tracks: &[Track],
    progress: &mut [Progress],
    index: usize,
    events: &[PlayerEvent],
) -> Result<Progress, Refusal> {
    for &event in events {
        let next = apply(tracks, progress, index, event)?;
        if let Some(slot) = progress.get_mut(index) {
            *slot = next;
        }
    }
    progress.get(index).copied().ok_or(Refusal::NotItsTurn)
}

#[test]
fn parts_share_a_track_until_another_recording_starts() -> Result<(), serde_json::Error> {
    let (talk, pool, other, text) = (
        audio("talk.mp3")?,
        audio("talk.mp3")?,
        audio("b.mp3")?,
        passage()?,
    );
    let sections = [
        (1, Paper::Listening, &text),
        (2, Paper::Listening, &talk),
        (3, Paper::Listening, &pool),
        (4, Paper::Listening, &text),
        (5, Paper::Listening, &other),
        (6, Paper::Reading, &talk),
    ];
    let found = tracks(sections);
    let parts: Vec<_> = found
        .iter()
        .map(|track| track.section_ids.clone())
        .collect();
    assert_eq!(parts, [vec![2, 3, 4], vec![5]]);
    assert_eq!(
        (found[0].section_id, found[0].plays, found[0].locked),
        (2, 1, true)
    );
    Ok(())
}

#[test]
fn a_locked_track_plays_only_its_plays() {
    let tracks = [locked(1, 2)];
    let mut progress = [Progress::default()];
    let twice = [
        PlayerEvent::Start,
        PlayerEvent::Ended,
        PlayerEvent::Start,
        PlayerEvent::Ended,
    ];
    let heard = play(&tracks, &mut progress, 0, &twice);
    assert_eq!(
        heard.map(|done| (done.plays_started, done.phase)),
        Ok((2, Phase::Ended))
    );
    assert_eq!(
        apply(&tracks, &progress, 0, PlayerEvent::Start),
        Err(Refusal::NoPlaysLeft)
    );
}

#[test]
fn a_play_under_way_neither_restarts_nor_goes_back() {
    let tracks = [locked(1, 2)];
    let mut progress = [Progress::default()];
    let events = [
        PlayerEvent::Start,
        PlayerEvent::Progress { position_ms: 9_000 },
    ];
    assert!(play(&tracks, &mut progress, 0, &events).is_ok());
    assert_eq!(
        apply(&tracks, &progress, 0, PlayerEvent::Start),
        Err(Refusal::NotNow)
    );
    let back = apply(
        &tracks,
        &progress,
        0,
        PlayerEvent::Progress { position_ms: 1_000 },
    );
    assert_eq!(back.map(|now| now.position_ms), Ok(9_000));
}

#[test]
fn a_stopped_play_resumes_where_it_stopped_without_a_new_play() {
    let tracks = [locked(1, 1)];
    let mut progress = [Progress::default()];
    let events = [
        PlayerEvent::Start,
        PlayerEvent::Stopped {
            position_ms: 30_000,
        },
        PlayerEvent::Resume,
    ];
    let resumed = play(&tracks, &mut progress, 0, &events);
    let expected = (1, Phase::Playing, 30_000);
    assert_eq!(
        resumed.map(|now| (now.plays_started, now.phase, now.position_ms)),
        Ok(expected)
    );
}

#[test]
fn a_reload_during_a_play_resumes_it_and_keeps_the_limit() {
    // A reload leaves the play "playing" on the server: the page resumes it.
    let tracks = [locked(1, 1)];
    let mut progress = [Progress::default()];
    let events = [
        PlayerEvent::Start,
        PlayerEvent::Progress { position_ms: 5_000 },
    ];
    assert!(play(&tracks, &mut progress, 0, &events).is_ok());
    assert_eq!(
        apply(&tracks, &progress, 0, PlayerEvent::Start),
        Err(Refusal::NotNow)
    );
    let resumed = apply(&tracks, &progress, 0, PlayerEvent::Resume);
    assert_eq!(
        resumed.map(|now| (now.plays_started, now.position_ms)),
        Ok((1, 5_000))
    );
}

#[test]
fn a_track_waits_for_the_one_before_and_closes_it() {
    let tracks = [locked(1, 2), locked(2, 1)];
    let mut progress = [Progress::default(); 2];
    assert_eq!(turn(&tracks, &progress, 1), Turn::Waiting);
    assert_eq!(
        apply(&tracks, &progress, 1, PlayerEvent::Start),
        Err(Refusal::NotItsTurn)
    );
    assert!(
        play(
            &tracks,
            &mut progress,
            0,
            &[PlayerEvent::Start, PlayerEvent::Ended]
        )
        .is_ok()
    );
    assert!(play(&tracks, &mut progress, 1, &[PlayerEvent::Start]).is_ok());
    // The first track had a play left; the second's start closed it.
    assert_eq!(turn(&tracks, &progress, 0), Turn::Closed);
    assert_eq!(
        apply(&tracks, &progress, 0, PlayerEvent::Start),
        Err(Refusal::NotItsTurn)
    );
}

#[test]
fn the_second_load_error_in_a_row_skips_the_track() {
    let tracks = [locked(1, 1), locked(2, 1)];
    let mut progress = [Progress::default(); 2];
    let once = [PlayerEvent::Start, PlayerEvent::Error { position_ms: 0 }];
    let stopped = play(&tracks, &mut progress, 0, &once);
    assert_eq!(stopped.map(|now| now.phase), Ok(Phase::Stopped));
    let again = [PlayerEvent::Resume, PlayerEvent::Error { position_ms: 0 }];
    let skipped = play(&tracks, &mut progress, 0, &again);
    assert_eq!(
        skipped.map(|now| (now.phase, now.plays_started)),
        Ok((Phase::Skipped, 1))
    );
    assert_eq!(turn(&tracks, &progress, 1), Turn::Open);
    assert_eq!(
        apply(&tracks, &progress, 0, PlayerEvent::Resume),
        Err(Refusal::NotNow)
    );
}

#[test]
fn a_play_that_moved_on_forgets_its_errors() {
    let tracks = [locked(1, 1)];
    let mut progress = [Progress::default()];
    let events = [
        PlayerEvent::Start,
        PlayerEvent::Error { position_ms: 0 },
        PlayerEvent::Resume,
        PlayerEvent::Progress { position_ms: 4_000 },
        PlayerEvent::Error { position_ms: 4_000 },
    ];
    let now = play(&tracks, &mut progress, 0, &events);
    assert_eq!(
        now.map(|now| (now.phase, now.errors)),
        Ok((Phase::Stopped, 1))
    );
}

#[test]
fn an_unlocked_track_plays_freely_and_opens_the_next_once_started() {
    let free = Track {
        locked: false,
        ..locked(1, 1)
    };
    let tracks = [free, locked(2, 1)];
    let mut progress = [Progress::default(); 2];
    let events = [
        PlayerEvent::Start,
        PlayerEvent::Start,
        PlayerEvent::Ended,
        PlayerEvent::Start,
    ];
    let now = play(&tracks, &mut progress, 0, &events);
    assert_eq!(
        now.map(|now| (now.plays_started, now.phase)),
        Ok((3, Phase::Playing))
    );
    assert_eq!(turn(&tracks, &progress, 1), Turn::Open);
}

#[test]
fn a_late_report_after_the_end_changes_nothing() {
    let tracks = [locked(1, 1)];
    let mut progress = [Progress::default()];
    let ended = play(
        &tracks,
        &mut progress,
        0,
        &[PlayerEvent::Start, PlayerEvent::Ended],
    );
    assert!(ended.is_ok());
    let late = [
        PlayerEvent::Progress { position_ms: 2_000 },
        PlayerEvent::Stopped { position_ms: 2_000 },
        PlayerEvent::Ended,
    ];
    assert_eq!(play(&tracks, &mut progress, 0, &late), ended);
}

#[test]
fn positions_are_checked() {
    assert!(PlayerEvent::Progress { position_ms: 0 }.position_ok());
    assert!(!PlayerEvent::Progress { position_ms: -1 }.position_ok());
    assert!(
        !PlayerEvent::Error {
            position_ms: i32::MAX
        }
        .position_ok()
    );
    assert!(PlayerEvent::Start.position_ok());
}
