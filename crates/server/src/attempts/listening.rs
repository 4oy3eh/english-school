//! Listening as a state machine (step 3.2c): which parts of the Listening
//! paper share a recording (a track), and what a student's player may do
//! with each track. Pure: the routes in `tracks.rs` read and write the
//! state, `listening_tests.rs` tests the rules.
//!
//! The rules (`docs/DECISIONS.md`, "Exam runner"):
//!
//! - tracks play strictly in order: a track opens once every track before
//!   it ended or was skipped (an unlocked one: once started), and starting
//!   it closes every track before it;
//! - a locked track plays at most its `plays` times, with no pause;
//! - a play stopped by the browser or by a reload resumes where it stopped
//!   without spending a play;
//! - the second load error in a row skips the track, so the tracks after
//!   it stay reachable.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::exams::{content::Stimulus, papers::Paper};

/// Furthest position a player reports: a day of audio.
pub const MAX_POSITION_MS: i32 = 24 * 60 * 60 * 1000;

/// Load errors in a row that skip a track.
const ERRORS_TO_SKIP: u8 = 2;

/// One recording and the parts it plays under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// The part that starts it: the track's id in the API.
    pub section_id: i64,
    /// The parts it plays under, in order, the first included.
    pub section_ids: Vec<i64>,
    /// Asset id of the recording.
    pub asset_id: String,
    /// How many times a student may start it.
    pub plays: u8,
    /// No pause, no seeking, plays counted.
    pub locked: bool,
}

/// The tracks of `sections` (id, paper and stimulus, in the order the
/// student gets them), in play order. Only parts of the Listening paper
/// play: a part whose recording differs from the current track's starts a
/// new track; the same recording or a part without one continues it; a
/// part before any recording has none.
pub fn tracks<'stimulus>(
    sections: impl IntoIterator<Item = (i64, Paper, &'stimulus Stimulus)>,
) -> Vec<Track> {
    let mut found: Vec<Track> = Vec::new();
    for (id, paper, stimulus) in sections {
        if paper != Paper::Listening {
            continue;
        }
        let current = found.last_mut();
        match stimulus.playback() {
            Some(playback)
                if current
                    .as_ref()
                    .is_none_or(|track| track.asset_id != playback.asset_id) =>
            {
                found.push(Track {
                    section_id: id,
                    section_ids: vec![id],
                    asset_id: playback.asset_id.to_owned(),
                    plays: playback.plays.get(),
                    locked: playback.locked,
                });
            }
            _ => {
                if let Some(track) = current {
                    track.section_ids.push(id);
                }
            }
        }
    }
    found
}

/// Where a track's player stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Not started yet.
    #[default]
    Ready,
    /// A play is under way (or the page was closed during it).
    Playing,
    /// A play stopped before its end: it resumes where it stopped.
    Stopped,
    /// The last play reached the end.
    Ended,
    /// Could not be played: the tracks after it opened.
    Skipped,
}

/// A student's progress through one track.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    /// Plays started.
    pub plays_started: u8,
    /// Where the player stands.
    pub phase: Phase,
    /// How far the current play got.
    pub position_ms: i32,
    /// Load errors since the play last moved on.
    pub errors: u8,
}

impl Progress {
    /// Whether the track was ever started or skipped: a later track that was
    /// closes the ones before it.
    const fn touched(self) -> bool {
        self.plays_started > 0 || matches!(self.phase, Phase::Skipped)
    }

    /// Whether the tracks after `track` may start.
    const fn lets_next(self, track: &Track) -> bool {
        matches!(self.phase, Phase::Ended | Phase::Skipped)
            || (!track.locked && self.plays_started > 0)
    }
}

/// Whether a track may play now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Turn {
    /// A track before it has not ended yet.
    Waiting,
    /// It may play.
    Open,
    /// A track after it started: it plays no more.
    Closed,
}

/// The turn of track `index`, given every track's progress (same order).
#[must_use]
pub fn turn(tracks: &[Track], progress: &[Progress], index: usize) -> Turn {
    let after = progress.get(index + 1..).unwrap_or_default();
    if after.iter().any(|later| later.touched()) {
        return Turn::Closed;
    }
    let before = tracks.iter().zip(progress).take(index);
    if before
        .into_iter()
        .all(|(track, done)| done.lets_next(track))
    {
        Turn::Open
    } else {
        Turn::Waiting
    }
}

/// What a player reports: a student's, or on site the teacher's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PlayerEvent {
    /// Starts a play: spends one.
    Start,
    /// Goes on with a stopped play (after a refusal of the browser or a
    /// reload) from where it stopped: spends none.
    Resume,
    /// How far the play got.
    Progress {
        /// Milliseconds from the start of the recording.
        position_ms: i32,
    },
    /// The play reached the end.
    Ended,
    /// The browser stopped the play (the screen locked, the page closed).
    Stopped {
        /// Milliseconds from the start of the recording.
        position_ms: i32,
    },
    /// The recording failed to load or to decode.
    Error {
        /// Milliseconds from the start of the recording.
        position_ms: i32,
    },
}

impl PlayerEvent {
    /// Whether its position is from 0 to [`MAX_POSITION_MS`].
    #[must_use]
    pub const fn position_ok(self) -> bool {
        match self {
            Self::Progress { position_ms }
            | Self::Stopped { position_ms }
            | Self::Error { position_ms } => position_ms >= 0 && position_ms <= MAX_POSITION_MS,
            Self::Start | Self::Resume | Self::Ended => true,
        }
    }
}

/// Why an event was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The track is waiting for an earlier one or closed by a later one.
    NotItsTurn,
    /// A locked track played as often as it may.
    NoPlaysLeft,
    /// The event does not fit where the player stands, such as a start
    /// during a play of a locked track, or a resume with nothing stopped.
    NotNow,
}

/// The progress of track `index` after `event`, given every track's
/// progress (same order as `tracks`). An event that changes nothing, such
/// as a late report after the end, gives the progress unchanged.
///
/// # Errors
///
/// Refuses an event the rules do not allow.
pub fn apply(
    tracks: &[Track],
    progress: &[Progress],
    index: usize,
    event: PlayerEvent,
) -> Result<Progress, Refusal> {
    let (Some(track), Some(&now)) = (tracks.get(index), progress.get(index)) else {
        return Err(Refusal::NotItsTurn);
    };
    if turn(tracks, progress, index) != Turn::Open {
        return Err(Refusal::NotItsTurn);
    }
    match event {
        PlayerEvent::Start => start(track, now),
        PlayerEvent::Resume => match now.phase {
            Phase::Playing | Phase::Stopped => Ok(Progress {
                phase: Phase::Playing,
                ..now
            }),
            Phase::Ready | Phase::Ended | Phase::Skipped => Err(Refusal::NotNow),
        },
        PlayerEvent::Progress { position_ms } => Ok(moved(now, position_ms)),
        PlayerEvent::Ended => Ok(match now.phase {
            Phase::Playing => Progress {
                phase: Phase::Ended,
                position_ms: 0,
                errors: 0,
                ..now
            },
            _ => now,
        }),
        PlayerEvent::Stopped { position_ms } => Ok(match now.phase {
            Phase::Playing => Progress {
                phase: Phase::Stopped,
                ..moved(now, position_ms)
            },
            _ => now,
        }),
        PlayerEvent::Error { position_ms } => failed(now, position_ms),
    }
}

/// A new play of `track`: a locked one only from rest and with plays left.
fn start(track: &Track, now: Progress) -> Result<Progress, Refusal> {
    if track.locked {
        if !matches!(now.phase, Phase::Ready | Phase::Ended) {
            return Err(Refusal::NotNow);
        }
        if now.plays_started >= track.plays {
            return Err(Refusal::NoPlaysLeft);
        }
    } else if now.phase == Phase::Skipped {
        return Err(Refusal::NotNow);
    }
    Ok(Progress {
        plays_started: now.plays_started.saturating_add(1),
        phase: Phase::Playing,
        position_ms: 0,
        errors: 0,
    })
}

/// `now` with the play at `position_ms` when that is further on (a play
/// that moved has no errors in a row); only a play under way moves.
fn moved(now: Progress, position_ms: i32) -> Progress {
    if now.phase != Phase::Playing || position_ms <= now.position_ms {
        return now;
    }
    Progress {
        position_ms,
        errors: 0,
        ..now
    }
}

/// A load error of a play under way or stopped: it stops, and the second in
/// a row skips the track.
fn failed(now: Progress, position_ms: i32) -> Result<Progress, Refusal> {
    if !matches!(now.phase, Phase::Playing | Phase::Stopped) {
        return Err(Refusal::NotNow);
    }
    let errors = now.errors.saturating_add(1);
    Ok(Progress {
        phase: if errors >= ERRORS_TO_SKIP {
            Phase::Skipped
        } else {
            Phase::Stopped
        },
        position_ms: now.position_ms.max(position_ms),
        errors,
        ..now
    })
}
