//! The student's routes of an attempt: read it, save an answer, say which
//! part is on the screen, submit, and start again when the teacher gave
//! time. Every change checks the attempt's time at the server's clock.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error,
    ledger::{Attempts, Change, locked_time, record, times},
    time::{AttemptTime, Time},
    tracks::{TrackView, attempt_tracks, sat_tracks},
    view::{StudentSection, student_sections},
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db,
    exams::{
        content::{Level, Skill, from_text},
        exam::load_sections,
        papers::{Paper, paper_for},
    },
    login, results,
};

/// Most bytes of one answer: a drawing's strokes fit.
const ANSWER_LIMIT: usize = 256 * 1024;

/// The student routes of attempts with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_attempt))
        .routes(routes!(save_answer))
        .routes(routes!(show_section))
        .routes(routes!(submit_attempt))
        .routes(routes!(resume_attempt))
}

/// An attempt of the logged-in student, with what it is sat on.
pub(super) struct Owned {
    /// The test.
    pub(super) assignment_id: i64,
    /// Whether the test is on site: its recordings play from the teacher's
    /// screen, not the student's.
    pub(super) on_site: bool,
    /// The exam version it is sat on.
    pub(super) version_id: i64,
    /// The exam.
    exam_id: i64,
    /// The version's level.
    pub(super) level: Level,
    /// The test's title.
    title: String,
    /// The papers sat.
    pub(super) papers: Vec<Paper>,
    /// The part last on the student's screen.
    section_id: Option<i64>,
}

/// Attempt `id` when it is `student`'s; `None` otherwise.
pub(super) async fn owned(
    connection: &mut PgConnection,
    id: i64,
    student: i64,
) -> Result<Option<Owned>, db::Error> {
    let Some(row) = sqlx::query!(
        r#"SELECT t.assignment_id, a.kind = 'on_site' AS "on_site!", t.version_id, t.section_id,
                v.exam_id, v.level, a.title, a.papers
         FROM exam_attempts t
         JOIN exam_versions v ON v.id = t.version_id
         JOIN assignments a ON a.id = t.assignment_id
         WHERE t.id = $1 AND t.student_id = $2"#,
        id,
        student
    )
    .fetch_optional(connection)
    .await?
    else {
        return Ok(None);
    };
    Ok(Some(Owned {
        assignment_id: row.assignment_id,
        on_site: row.on_site,
        version_id: row.version_id,
        exam_id: row.exam_id,
        level: from_text(&row.level)?,
        title: row.title,
        papers: (row.papers.iter())
            .map(|paper| from_text(paper))
            .collect::<Result<_, _>>()?,
        section_id: row.section_id,
    }))
}

/// An attempt as its student sees it.
#[derive(Serialize, ToSchema)]
struct AttemptView {
    /// Attempt id.
    id: i64,
    /// The test's title.
    title: String,
    /// The exam: its pictures and recordings are at
    /// `/api/exams/{exam_id}/assets/{name}`.
    exam_id: i64,
    /// The exam's level.
    level: Level,
    /// Where the time stands.
    time: AttemptTime,
    /// The part last on the screen: a reload resumes there.
    section_id: Option<i64>,
    /// The parts of the test's papers, without answer keys.
    sections: Vec<StudentSection>,
    /// The answers saved so far.
    answers: Vec<SavedAnswer>,
    /// The recordings of the Listening paper in play order, with the
    /// student's progress; empty on site.
    tracks: Vec<TrackView>,
    /// An on-site test: its recordings play from the teacher's speaker, so
    /// the student's screen plays none.
    on_site: bool,
}

/// An answer saved to an item.
#[derive(Serialize, ToSchema)]
struct SavedAnswer {
    /// The item.
    item_id: i64,
    /// The answer: an option key or the text typed.
    answer: String,
    /// The client's counter it was saved with: the next save sends more.
    revision: i32,
}

/// The logged-in student's attempt: the exam without keys, the answers and
/// the time.
#[utoipa::path(
    get,
    path = "/api/my/attempts/{id}",
    tag = TAG,
    params(("id" = i64, Path, description = "Attempt id")),
    responses(
        (status = OK, description = "The attempt", body = AttemptView),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
        (status = NOT_FOUND, description = "No such attempt of the student"),
    ),
)]
async fn get_attempt(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<AttemptView>, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    attempt_view(&state, id, student.id)
        .await
        .map_err(|error| internal_error("read an attempt", &*error))?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// Attempt `id` of `student` as the student sees it.
async fn attempt_view(
    state: &AppState,
    id: i64,
    student: i64,
) -> Result<Option<AttemptView>, db::Error> {
    let mut connection = state.pool.acquire().await?;
    let Some(attempt) = owned(&mut connection, id, student).await? else {
        return Ok(None);
    };
    let (mut times, now_ms) = times(&mut connection, Attempts::One(id)).await?;
    let Some(time) = times.remove(&id) else {
        return Ok(None);
    };
    let sections = load_sections(&mut connection, attempt.version_id, attempt.level).await?;
    let parts = sections
        .iter()
        .map(|section| (section.id, section.paper, &section.stimulus));
    // On site the recordings play from the teacher's screen: the room of
    // the test shows them (step 5.1c).
    let tracks = if attempt.on_site {
        Vec::new()
    } else {
        attempt_tracks(&mut connection, id, sat_tracks(&attempt.papers, parts)).await?
    };
    let answers = sqlx::query_as!(
        SavedAnswer,
        "SELECT item_id, answer, revision FROM attempt_answers
         WHERE attempt_id = $1 ORDER BY item_id",
        id
    )
    .fetch_all(&mut *connection)
    .await?;
    Ok(Some(AttemptView {
        id,
        title: attempt.title,
        exam_id: attempt.exam_id,
        level: attempt.level,
        time: AttemptTime::new(time, now_ms),
        section_id: attempt.section_id,
        sections: student_sections(sections, &attempt.papers, id)?,
        answers,
        tracks,
        on_site: attempt.on_site,
    }))
}

/// An answer as the runner saves it.
#[derive(Deserialize, ToSchema)]
struct AnswerInput {
    /// The answer: an option key or the text typed; empty clears it.
    answer: String,
    /// The client's counter for this item, more than the saved one: a
    /// save with a lower one (a retry arriving late) changes nothing.
    revision: i32,
}

/// What a change of the student came to.
enum Outcome {
    /// Done; the time after it.
    Done(AttemptTime),
    /// No such attempt of the student, or item or part of it (`404`).
    NotFound,
    /// The time does not allow it (`409`).
    Refused,
    /// The teacher of a mock exam shows another part (`423`).
    Locked,
}

/// The response of an outcome.
fn respond(
    outcome: Result<Outcome, db::Error>,
    operation: &str,
) -> Result<Json<AttemptTime>, StatusCode> {
    match outcome {
        Ok(Outcome::Done(time)) => Ok(Json(time)),
        Ok(Outcome::NotFound) => Err(StatusCode::NOT_FOUND),
        Ok(Outcome::Refused) => Err(StatusCode::CONFLICT),
        Ok(Outcome::Locked) => Err(StatusCode::LOCKED),
        Err(error) => Err(internal_error(operation, &*error)),
    }
}

/// Saves the student's answer to an item of the attempt, while its time
/// runs and for a few seconds after it ran out.
#[utoipa::path(
    put,
    path = "/api/my/attempts/{id}/answers/{item_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Attempt id"),
        ("item_id" = i64, Path, description = "Item id"),
    ),
    request_body = AnswerInput,
    responses(
        (status = OK, description = "Saved, or a newer answer was saved before: the time", body = AttemptTime),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
        (status = NOT_FOUND, description = "No such attempt of the student, or the item is not in its papers"),
        (status = CONFLICT, description = "The time ran out or the student submitted"),
        (status = LOCKED, description = "A mock exam runs teacher-paced and the item is outside the part the teacher shows"),
        (status = PAYLOAD_TOO_LARGE, description = "The answer is over 256 KiB"),
        (status = UNPROCESSABLE_ENTITY, description = "The revision is not positive"),
    ),
)]
async fn save_answer(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, item_id)): Path<(i64, i64)>,
    Json(input): Json<AnswerInput>,
) -> Result<Json<AttemptTime>, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    if input.answer.len() > ANSWER_LIMIT {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    if input.revision <= 0 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let target = Target::Answer {
        item: item_id,
        answer: &input.answer,
        revision: input.revision,
    };
    respond(
        change(&state, id, student.id, target).await,
        "save an answer",
    )
}

/// The part on the student's screen.
#[derive(Deserialize, ToSchema)]
struct SectionInput {
    /// The section shown.
    section_id: i64,
}

/// Records the part on the student's screen: a reload resumes there, and
/// the first time a part is shown starts the response time of its items.
#[utoipa::path(
    put,
    path = "/api/my/attempts/{id}/section",
    tag = TAG,
    params(("id" = i64, Path, description = "Attempt id")),
    request_body = SectionInput,
    responses(
        (status = OK, description = "Recorded: the time", body = AttemptTime),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
        (status = NOT_FOUND, description = "No such attempt of the student, or the part is not in its papers"),
        (status = CONFLICT, description = "The time ran out or the student submitted"),
    ),
)]
async fn show_section(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<SectionInput>,
) -> Result<Json<AttemptTime>, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    let target = Target::Section(input.section_id);
    respond(
        change(&state, id, student.id, target).await,
        "record the part shown",
    )
}

/// What a change during the run writes.
#[derive(Clone, Copy)]
enum Target<'input> {
    /// An answer to an item.
    Answer {
        /// The item.
        item: i64,
        /// The answer.
        answer: &'input str,
        /// The client's counter.
        revision: i32,
    },
    /// This part is on the screen.
    Section(i64),
}

/// Writes `target` of attempt `id` when it is `student`'s, the item or
/// part is in its papers, and its time takes answers; an answer also only
/// in the part a teacher-paced mock exam shows. The test's room hears of
/// it.
async fn change(
    state: &AppState,
    id: i64,
    student: i64,
    target: Target<'_>,
) -> Result<Outcome, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let Some(attempt) = owned(&mut transaction, id, student).await? else {
        return Ok(Outcome::NotFound);
    };
    if !is_sat(&mut transaction, &attempt, target).await? {
        return Ok(Outcome::NotFound);
    }
    if let (Target::Answer { item, .. }, Some(shown)) =
        (target, state.lessons.paced_section(attempt.assignment_id))
    {
        let section = section_of_item(&mut transaction, attempt.version_id, item).await?;
        if section != Some(shown) {
            return Ok(Outcome::Locked);
        }
    }
    // A save shares the row with other saves; moving the screen updates it.
    let exclusive = matches!(target, Target::Section(_));
    let Some((time, now_ms)) = locked_time(&mut transaction, id, exclusive).await? else {
        return Ok(Outcome::NotFound);
    };
    if !time.takes_answers(now_ms) {
        return Ok(Outcome::Refused);
    }
    match target {
        Target::Answer {
            item,
            answer,
            revision,
        } => store_answer(&mut transaction, id, item, answer, revision).await?,
        Target::Section(section) => store_section(&mut transaction, id, section).await?,
    }
    transaction.commit().await?;
    state.lessons.test_changed(attempt.assignment_id);
    Ok(Outcome::Done(AttemptTime::new(time, now_ms)))
}

/// Whether the item or part of `target` belongs to a paper `attempt` sits.
async fn is_sat(
    connection: &mut PgConnection,
    attempt: &Owned,
    target: Target<'_>,
) -> Result<bool, db::Error> {
    let section = match target {
        Target::Answer { item, .. } => {
            section_of_item(connection, attempt.version_id, item).await?
        }
        Target::Section(section) => Some(section),
    };
    let skill = match section {
        Some(section) => skill_of(connection, attempt.version_id, section).await?,
        None => None,
    };
    Ok(skill.is_some_and(|skill| attempt.papers.contains(&paper_for(attempt.level, skill))))
}

/// The section of `item` in `version`, if it is one of its items.
async fn section_of_item(
    connection: &mut PgConnection,
    version: i64,
    item: i64,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT i.section_id FROM exam_items i JOIN exam_sections s ON s.id = i.section_id
         WHERE i.id = $1 AND s.version_id = $2",
        item,
        version
    )
    .fetch_optional(connection)
    .await
}

/// The skill of `section` in `version`, if it is one of its sections.
async fn skill_of(
    connection: &mut PgConnection,
    version: i64,
    section: i64,
) -> Result<Option<Skill>, db::Error> {
    let skill = sqlx::query_scalar!(
        "SELECT skill FROM exam_sections WHERE id = $1 AND version_id = $2",
        section,
        version
    )
    .fetch_optional(connection)
    .await?;
    Ok(skill.as_deref().map(from_text).transpose()?)
}

/// Stores `answer` with its revision unless a newer one is stored.
async fn store_answer(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
    answer: &str,
    revision: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO attempt_answers
             (attempt_id, item_id, answer, revision, first_answered_at, answered_at)
         VALUES ($1, $2, $3, $4, clock_timestamp(), clock_timestamp())
         ON CONFLICT (attempt_id, item_id) DO UPDATE
             SET answer = EXCLUDED.answer, revision = EXCLUDED.revision,
                 answered_at = EXCLUDED.answered_at
             WHERE attempt_answers.revision < EXCLUDED.revision",
        attempt,
        item,
        answer,
        revision
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Makes `section` the part on the screen and notes when it was first
/// shown.
async fn store_section(
    connection: &mut PgConnection,
    attempt: i64,
    section: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE exam_attempts SET section_id = $2 WHERE id = $1",
        attempt,
        section
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO attempt_sections_seen (attempt_id, section_id, first_seen_at)
         VALUES ($1, $2, clock_timestamp())
         ON CONFLICT DO NOTHING",
        attempt,
        section
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Submits the attempt: its time stops; minutes left are not kept.
#[utoipa::path(
    post,
    path = "/api/my/attempts/{id}/submit",
    tag = TAG,
    params(("id" = i64, Path, description = "Attempt id")),
    responses(
        (status = OK, description = "Submitted: the time", body = AttemptTime),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
        (status = NOT_FOUND, description = "No such attempt of the student"),
        (status = CONFLICT, description = "Its time is not running: it ran out or was submitted"),
    ),
)]
async fn submit_attempt(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<AttemptTime>, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    let outcome = stop_or_start(&state, id, student.id, Change::Submit).await;
    respond(outcome, "submit an attempt")
}

/// Starts the attempt again: the minutes the teacher gave after its time
/// stopped run from now.
#[utoipa::path(
    post,
    path = "/api/my/attempts/{id}/resume",
    tag = TAG,
    params(("id" = i64, Path, description = "Attempt id")),
    responses(
        (status = OK, description = "Started: the time", body = AttemptTime),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
        (status = NOT_FOUND, description = "No such attempt of the student"),
        (status = CONFLICT, description = "No minutes wait: the time runs, or nothing was given"),
    ),
)]
async fn resume_attempt(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<AttemptTime>, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    let outcome = stop_or_start(&state, id, student.id, Change::Resume).await;
    respond(outcome, "start an attempt again")
}

/// Records a submit (while the time runs) or a resume (while minutes
/// wait) of `student`'s attempt `id`.
async fn stop_or_start(
    state: &AppState,
    id: i64,
    student: i64,
    change: Change,
) -> Result<Outcome, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let Some(attempt) = owned(&mut transaction, id, student).await? else {
        return Ok(Outcome::NotFound);
    };
    let Some((time, _)) = locked_time(&mut transaction, id, true).await? else {
        return Ok(Outcome::NotFound);
    };
    let allowed = match change {
        Change::Submit => matches!(time, Time::Running { .. }),
        Change::Resume => time.may_resume(),
        Change::Grant { .. } => false,
    };
    if !allowed {
        return Ok(Outcome::Refused);
    }
    record(&mut transaction, id, change).await?;
    let Some((after, now_ms)) = locked_time(&mut transaction, id, true).await? else {
        return Ok(Outcome::NotFound);
    };
    // Graded before the student hears back: a submit never leaves an
    // attempt waiting for a job.
    results::grade_if_due(&mut transaction, id, after, now_ms).await?;
    transaction.commit().await?;
    state.lessons.test_changed(attempt.assignment_id);
    tracing::info!(attempt = id, student, ?change, "attempt time changed");
    Ok(Outcome::Done(AttemptTime::new(after, now_ms)))
}
