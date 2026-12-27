//! The listening tracks of an attempt in the database (`attempt_tracks`)
//! and the student's route that moves them. The rules are the pure
//! functions of [`super::listening`]; here they are kept at the server, so
//! a reload neither resets a play limit nor loses the place.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error,
    ledger::locked_time,
    listening::{Phase, PlayerEvent, Progress, Refusal, Track, Turn, apply, tracks, turn},
    student::{Owned, owned},
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db,
    exams::{
        content::{Stimulus, from_text, to_text},
        papers::{Paper, paper_for},
    },
    login,
};

/// The student route of tracks with its OpenAPI operation.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(play_track))
}

/// A recording of the Listening paper as its student sees it, or on site
/// the room of the test.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TrackView {
    /// The part that starts it: the id its route takes.
    section_id: i64,
    /// The parts it plays under, in order, the first included.
    section_ids: Vec<i64>,
    /// Asset id of the recording.
    asset_id: String,
    /// How many times it may start when locked.
    plays: u8,
    /// No pause, no seeking, plays counted; unlocked, played freely.
    locked: bool,
    /// Plays started.
    plays_started: u8,
    /// Where its player stands.
    phase: Phase,
    /// How far the current play got: a stopped play resumes there.
    position_ms: i32,
    /// Whether it may play now.
    turn: Turn,
}

/// The tracks of `sections` (id, paper and stimulus in the student's
/// order) when `papers` include Listening; none otherwise.
pub fn sat_tracks<'stimulus>(
    papers: &[Paper],
    sections: impl IntoIterator<Item = (i64, Paper, &'stimulus Stimulus)>,
) -> Vec<Track> {
    if papers.contains(&Paper::Listening) {
        tracks(sections)
    } else {
        Vec::new()
    }
}

/// `tracks` of `attempt` with the student's progress through them.
///
/// # Errors
///
/// Fails when the database fails or a stored phase is unknown.
pub async fn attempt_tracks(
    connection: &mut PgConnection,
    attempt: i64,
    tracks: Vec<Track>,
) -> Result<Vec<TrackView>, db::Error> {
    let progress = stored(connection, attempt, &tracks).await?;
    Ok(track_views(tracks, &progress))
}

/// The views of `tracks` with their `progress` (same order).
#[must_use]
pub fn track_views(tracks: Vec<Track>, progress: &[Progress]) -> Vec<TrackView> {
    let turns: Vec<Turn> = (0..tracks.len())
        .map(|index| turn(&tracks, progress, index))
        .collect();
    (tracks.into_iter().zip(progress).zip(turns))
        .map(|((track, progress), turn)| TrackView {
            section_id: track.section_id,
            section_ids: track.section_ids,
            asset_id: track.asset_id,
            plays: track.plays,
            locked: track.locked,
            plays_started: progress.plays_started,
            phase: progress.phase,
            position_ms: progress.position_ms,
            turn,
        })
        .collect()
}

/// The stored progress of `attempt` through each of `tracks`, in their
/// order; a track never started has the default.
async fn stored(
    connection: &mut PgConnection,
    attempt: i64,
    tracks: &[Track],
) -> Result<Vec<Progress>, db::Error> {
    let rows = sqlx::query!(
        "SELECT section_id, plays_started, phase, position_ms, errors
         FROM attempt_tracks WHERE attempt_id = $1",
        attempt
    )
    .fetch_all(connection)
    .await?;
    let mut by_section = HashMap::new();
    for row in rows {
        let progress = Progress {
            plays_started: u8::try_from(row.plays_started).unwrap_or(u8::MAX),
            phase: from_text(&row.phase)?,
            position_ms: row.position_ms,
            errors: u8::try_from(row.errors).unwrap_or(u8::MAX),
        };
        by_section.insert(row.section_id, progress);
    }
    Ok(tracks
        .iter()
        .map(|track| (by_section.get(&track.section_id).copied()).unwrap_or_default())
        .collect())
}

/// Writes `progress` of the track `section` starts in `attempt`.
async fn store(
    connection: &mut PgConnection,
    attempt: i64,
    section: i64,
    progress: Progress,
) -> Result<(), db::Error> {
    sqlx::query!(
        "INSERT INTO attempt_tracks
             (attempt_id, section_id, plays_started, phase, position_ms, errors, changed_at)
         VALUES ($1, $2, $3, $4, $5, $6, clock_timestamp())
         ON CONFLICT (attempt_id, section_id) DO UPDATE
             SET plays_started = EXCLUDED.plays_started, phase = EXCLUDED.phase,
                 position_ms = EXCLUDED.position_ms, errors = EXCLUDED.errors,
                 changed_at = EXCLUDED.changed_at",
        attempt,
        section,
        i16::from(progress.plays_started),
        to_text(&progress.phase)?,
        progress.position_ms,
        i16::from(progress.errors)
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// What the student's player reports about a track: a start, a resume, how
/// far it got, its end, a stop or a load error.
#[utoipa::path(
    post,
    path = "/api/my/attempts/{id}/tracks/{section_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Attempt id"),
        ("section_id" = i64, Path, description = "The part that starts the track"),
    ),
    request_body = PlayerEvent,
    responses(
        (status = OK, description = "Recorded, or late and changing nothing: every track", body = Vec<TrackView>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
        (status = NOT_FOUND, description = "No such attempt of the student, or no track starts at the part"),
        (status = CONFLICT, description = "Refused: the test is on site (the teacher's player plays), a reset replaced the attempt, the time stopped, the track is not open, it has no plays left, or the event does not fit where it stands"),
        (status = UNPROCESSABLE_ENTITY, description = "The position is outside 0 to 24 hours"),
    ),
)]
async fn play_track(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, section_id)): Path<(i64, i64)>,
    Json(event): Json<PlayerEvent>,
) -> Result<Json<Vec<TrackView>>, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    if !event.position_ok() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    match moved(&state, id, student.id, section_id, event).await {
        Ok(Moved::Done(views)) => Ok(Json(views)),
        Ok(Moved::NotFound) => Err(StatusCode::NOT_FOUND),
        Ok(Moved::Refused) => Err(StatusCode::CONFLICT),
        Err(error) => Err(internal_error("move a listening track", &*error)),
    }
}

/// What a player's report came to.
enum Moved {
    /// Recorded: every track after it.
    Done(Vec<TrackView>),
    /// No such attempt of the student, or no such track (`404`).
    NotFound,
    /// The time or the rules do not allow it (`409`).
    Refused,
}

/// Applies `event` to the track `section` starts in `student`'s attempt
/// `id`, with the attempt's row locked, while its time takes answers.
async fn moved(
    state: &AppState,
    id: i64,
    student: i64,
    section: i64,
    event: PlayerEvent,
) -> Result<Moved, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let Some(attempt) = owned(&mut transaction, id, student).await? else {
        return Ok(Moved::NotFound);
    };
    // On site the recordings play from the teacher's screen (step 5.1c);
    // a replaced attempt takes nothing.
    if attempt.on_site || attempt.replaced {
        return Ok(Moved::Refused);
    }
    let Some((time, now_ms)) = locked_time(&mut transaction, id, true).await? else {
        return Ok(Moved::NotFound);
    };
    if !time.takes_answers(now_ms) {
        return Ok(Moved::Refused);
    }
    let tracks = listening_tracks(&mut transaction, &attempt).await?;
    let Some(index) = tracks.iter().position(|track| track.section_id == section) else {
        return Ok(Moved::NotFound);
    };
    let mut progress = stored(&mut transaction, id, &tracks).await?;
    let next = match apply(&tracks, &progress, index, event) {
        Ok(next) => next,
        Err(refusal) => {
            log_refusal(id, section, event, refusal);
            return Ok(Moved::Refused);
        }
    };
    if let Some(slot) = progress.get_mut(index).filter(|now| **now != next) {
        *slot = next;
        store(&mut transaction, id, section, next).await?;
        transaction.commit().await?;
        log_change(id, section, event, next);
    }
    Ok(Moved::Done(track_views(tracks, &progress)))
}

/// The tracks of `attempt`, read from its version's sections without their
/// items.
async fn listening_tracks(
    connection: &mut PgConnection,
    attempt: &Owned,
) -> Result<Vec<Track>, db::Error> {
    let rows = sqlx::query!(
        "SELECT id, skill, stimulus FROM exam_sections WHERE version_id = $1 ORDER BY position",
        attempt.version_id
    )
    .fetch_all(connection)
    .await?;
    let mut sections = Vec::with_capacity(rows.len());
    for row in rows {
        let paper = paper_for(attempt.level, from_text(&row.skill)?);
        let stimulus: Stimulus = serde_json::from_value(row.stimulus)?;
        sections.push((row.id, paper, stimulus));
    }
    let parts = (sections.iter()).map(|(id, paper, stimulus)| (*id, *paper, stimulus));
    Ok(sat_tracks(&attempt.papers, parts))
}

/// Logs a start, a stop, an error or a skip: the teacher's question "why did
/// the recording not play" is answered from the log.
fn log_change(attempt: i64, section: i64, event: PlayerEvent, now: Progress) {
    match event {
        PlayerEvent::Error { .. } if now.phase == Phase::Skipped => {
            tracing::warn!(
                attempt,
                section,
                "listening: a track failed twice and was skipped"
            );
        }
        PlayerEvent::Error { .. } => {
            tracing::warn!(attempt, section, "listening: a track failed to load");
        }
        PlayerEvent::Start
        | PlayerEvent::Resume
        | PlayerEvent::Stopped { .. }
        | PlayerEvent::Ended => tracing::info!(
            attempt,
            section,
            ?event,
            plays_started = now.plays_started,
            "listening: track changed"
        ),
        PlayerEvent::Progress { .. } => {}
    }
}

/// Logs a refused report: a page out of step with the server.
fn log_refusal(attempt: i64, section: i64, event: PlayerEvent, refusal: Refusal) {
    tracing::info!(
        attempt,
        section,
        ?event,
        ?refusal,
        "listening: report refused"
    );
}
