//! Reading what the Listening report needs: the recording each part
//! starts, the players' last states, the saves of each Listening answer
//! and the clues of each Listening item.
//!
//! An item's clues are found by what it asks ([`heard_key`]), among the
//! clues stored for its recording, so another group's copy and a key
//! widened later find them; two questions asking the same under one
//! recording take its clues in the order of their numbers.

use std::collections::{BTreeMap, HashMap};

use sqlx::PgConnection;

use super::{Clue, Heard, Save, TrackState, plays};
use crate::{
    exams::clues::heard_key,
    integrity::timeline::{
        Data,
        screening::{Revision, load::replay},
    },
};

/// Reads the Listening of the attempts `ids` into `data`, whose items are
/// read already.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn read(
    connection: &mut PgConnection,
    ids: &[i64],
    data: &mut Data,
) -> Result<(), sqlx::Error> {
    read_recordings(connection, ids, data).await?;
    read_tracks(connection, ids, data).await?;
    read_saves(connection, ids, data).await?;
    read_clues(connection, data).await
}

/// The recording each Listening part of the attempts `ids` starts: the
/// asset id of its stimulus' recording.
async fn read_recordings(
    connection: &mut PgConnection,
    ids: &[i64],
    data: &mut Data,
) -> Result<(), sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT s.id AS "id!",
                  COALESCE(s.stimulus->>'asset_id', s.stimulus->'audio'->>'asset_id') AS "recording!"
           FROM exam_attempts a JOIN exam_sections s ON s.version_id = a.version_id
           WHERE a.id = ANY($1) AND s.skill = 'listening'
             AND s.stimulus->>'kind' IN ('audio_asset', 'matching_pool')
             AND COALESCE(s.stimulus->>'asset_id', s.stimulus->'audio'->>'asset_id') IS NOT NULL"#,
        ids
    )
    .fetch_all(connection)
    .await?;
    data.recordings = rows
        .into_iter()
        .map(|row| (row.id, row.recording))
        .collect();
    Ok(())
}

/// The players' last states of the attempts `ids`, by recording.
async fn read_tracks(
    connection: &mut PgConnection,
    ids: &[i64],
    data: &mut Data,
) -> Result<(), sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT attempt_id, section_id, phase, position_ms, plays_started,
                  (extract(epoch FROM changed_at) * 1000)::bigint AS "at!"
           FROM attempt_tracks WHERE attempt_id = ANY($1)"#,
        ids
    )
    .fetch_all(connection)
    .await?;
    for row in rows {
        let Some(recording) = data.recordings.get(&row.section_id).cloned() else {
            continue;
        };
        let state = TrackState {
            phase: row.phase,
            position: i64::from(row.position_ms),
            plays: row.plays_started,
            changed_at: row.at,
        };
        let attempt = data.attempts.entry(row.attempt_id).or_default();
        attempt.tracks.insert(recording, state);
    }
    Ok(())
}

/// The saves of every Listening answer of the attempts `ids`, each with
/// the whole answer after it.
async fn read_saves(
    connection: &mut PgConnection,
    ids: &[i64],
    data: &mut Data,
) -> Result<(), sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT r.attempt_id, r.item_id, r.pos, r.del, r.ins,
                  (extract(epoch FROM r.at) * 1000)::bigint AS "at!"
           FROM answer_revisions r
           JOIN exam_items i ON i.id = r.item_id
           JOIN exam_sections s ON s.id = i.section_id
           WHERE r.attempt_id = ANY($1) AND s.skill = 'listening'
           ORDER BY r.attempt_id, r.item_id, r.revision"#,
        ids
    )
    .fetch_all(connection)
    .await?;
    let mut revisions: BTreeMap<(i64, i64), Vec<Revision>> = BTreeMap::new();
    for row in rows {
        revisions
            .entry((row.attempt_id, row.item_id))
            .or_default()
            .push(Revision {
                at: row.at,
                pos: usize::try_from(row.pos).unwrap_or(0),
                del: usize::try_from(row.del).unwrap_or(0),
                ins: row.ins,
            });
    }
    for ((attempt, item), saves) in revisions {
        let texts = replay(&saves);
        let found: Vec<Save> = (saves.iter().zip(texts))
            .map(|(save, text)| Save { at: save.at, text })
            .collect();
        data.attempts
            .entry(attempt)
            .or_default()
            .saves
            .insert(item, found);
    }
    Ok(())
}

/// The clues of every Listening item of `data` that has them.
async fn read_clues(connection: &mut PgConnection, data: &mut Data) -> Result<(), sqlx::Error> {
    let keys: HashMap<i64, String> = (data.items.iter())
        .filter(|(_, item)| item.skill == "listening")
        .map(|(id, item)| (*id, heard_key(&item.content)))
        .collect();
    let wanted: Vec<String> = keys.values().cloned().collect();
    let rows = sqlx::query!(
        r#"SELECT ci.heard_key, ci.recording, ci.recording_ms, ci.number, ci.choices,
                  ci.confidence, c.hearing, c.start_ms, c.end_ms
           FROM listening_clue_items ci JOIN listening_clues c ON c.item_id = ci.item_id
           WHERE ci.heard_key = ANY($1)
           ORDER BY ci.item_id, c.start_ms"#,
        &wanted
    )
    .fetch_all(connection)
    .await?;
    // By what the question asks and its recording, then by its number:
    // the same question stored for several versions is one.
    let mut stored: HashMap<(String, String), BTreeMap<i16, Heard>> = HashMap::new();
    for row in rows {
        let found = stored
            .entry((row.heard_key, row.recording.clone()))
            .or_default();
        let heard = found.entry(row.number).or_insert_with(|| Heard {
            recording: row.recording,
            length: i64::from(row.recording_ms),
            number: row.number,
            choices: row.choices,
            confidence: row.confidence,
            clues: Vec::new(),
        });
        let clue = Clue {
            hearing: row.hearing,
            start: i64::from(row.start_ms),
            end: i64::from(row.end_ms),
        };
        if !heard.clues.contains(&clue) {
            heard.clues.push(clue);
            heard.clues.sort_by_key(|clue| clue.start);
        }
    }
    let attempts: Vec<i64> = data.attempts.keys().copied().collect();
    for attempt in attempts {
        let matched = match_items(data, attempt, &keys, &stored);
        data.heard.extend(matched);
    }
    Ok(())
}

/// Attempt `attempt`'s Listening items matched to `stored` clues: the
/// k-th item asking the same under a recording takes the k-th question.
fn match_items(
    data: &Data,
    attempt: i64,
    keys: &HashMap<i64, String>,
    stored: &HashMap<(String, String), BTreeMap<i16, Heard>>,
) -> Vec<(i64, Heard)> {
    let mut taken: HashMap<(String, String), usize> = HashMap::new();
    let mut matched = Vec::new();
    for play in plays(data, attempt) {
        for item in play.items {
            let Some(key) = keys.get(&item) else {
                continue;
            };
            let pair = (key.clone(), play.recording.clone());
            let index = taken.entry(pair.clone()).or_insert(0);
            if let Some(heard) = stored
                .get(&pair)
                .and_then(|found| found.values().nth(*index))
            {
                matched.push((item, heard.clone()));
            }
            *index += 1;
        }
    }
    matched
}
