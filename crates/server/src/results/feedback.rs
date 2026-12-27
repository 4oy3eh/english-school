//! Feedback by skill on a work (step 4.2b). Once every question that
//! counts has its marks, the grading queues an `attempt.feedback` job with
//! what the AI is shown of the work (`feedback_prompt.rs`); later changes
//! of the marks queue nothing: the page says the text is stale and the
//! teacher asks again. The teacher approves the AI's text, edited or not,
//! and only an approved text that holds for the work as it is goes into
//! the printed report (domain rule 1).

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    feedback_prompt::{Basis, Feedback, KIND, basis, check, prompt},
    internal_error,
    job::{self, SatAttempt},
    work::{Work, attempt_of, marked_stop, read_work, work_marks},
    writing::{AiState, nonce, text_marks},
};
use crate::{
    AppState,
    ai::{
        jobs::enqueue,
        settings::{FeedbackLanguage, feedback_language},
    },
    attempts::ledger::locked_time,
    auth::{AuthSession, Role},
    db, login,
};

/// The teacher's routes of the feedback with their OpenAPI operations.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(approve_feedback))
        .routes(routes!(ask_feedback))
}

/// What the AI is shown of attempt `id` (sat as `sat`) as it is now;
/// `None` while a question that counts waits for its marks.
async fn current_basis(
    connection: &mut PgConnection,
    id: i64,
    sat: &SatAttempt,
) -> Result<Option<Basis>, db::Error> {
    let marks = work_marks(connection, id).await?;
    let answers: HashMap<i64, String> = (job::saved_answers(connection, id).await?.into_iter())
        .map(|(item_id, answer)| (item_id, answer.text))
        .collect();
    let texts = text_marks(connection, id).await?;
    Ok(basis(&sat.sections, sat.level, &marks, &answers, &texts))
}

/// Queues the first feedback job of attempt `id` (sat as `sat`) once every
/// question that counts has its marks. The caller holds the attempt's row
/// and has stored its marks.
///
/// # Errors
///
/// Fails when the database fails or a stored result does not read.
pub(super) async fn queue_first(
    connection: &mut PgConnection,
    id: i64,
    sat: &SatAttempt,
) -> Result<(), db::Error> {
    let queued = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM feedback_jobs WHERE attempt_id = $1) AS "queued!""#,
        id
    )
    .fetch_one(&mut *connection)
    .await?;
    if queued {
        return Ok(());
    }
    if let Some(basis) = current_basis(connection, id, sat).await? {
        ask(connection, id, &basis, None).await?;
    }
    Ok(())
}

/// Queues a job that writes the feedback on attempt `id` from `basis`, in
/// the school's language, asked for by `teacher` or, with `None`, by the
/// grading.
async fn ask(
    connection: &mut PgConnection,
    id: i64,
    basis: &Basis,
    teacher: Option<i64>,
) -> Result<(), db::Error> {
    let language = feedback_language(connection).await?;
    let nonce = nonce()?;
    let input = json!({
        "prompt": prompt(basis, language, &nonce),
        "skills": basis.skill_names(),
        "language": language,
    });
    let job = enqueue(&mut *connection, KIND, &input).await?;
    sqlx::query!(
        "INSERT INTO feedback_jobs (job_id, attempt_id, basis, language, asked_by)
         VALUES ($1, $2, $3, $4, $5)",
        job,
        id,
        serde_json::to_value(basis)?,
        language.as_str(),
        teacher
    )
    .execute(connection)
    .await?;
    tracing::info!(job, attempt = id, "feedback queued for the AI");
    Ok(())
}

/// `result` of job `job` as it is stored: feedback on the skills of the
/// work it writes about, trimmed; else why not, for the provider.
///
/// # Errors
///
/// Fails when the database fails or the job's basis does not read.
pub async fn check_result(
    connection: &mut PgConnection,
    job: i64,
    result: &Value,
) -> Result<Result<Value, String>, db::Error> {
    let Some(stored) =
        sqlx::query_scalar!("SELECT basis FROM feedback_jobs WHERE job_id = $1", job)
            .fetch_optional(connection)
            .await?
    else {
        return Ok(Err("the job writes about no work".to_owned()));
    };
    let basis: Basis = serde_json::from_value(stored)?;
    Ok(match check(&basis.skill_names(), result) {
        Ok(feedback) => Ok(serde_json::to_value(feedback)?),
        Err(reason) => Err(reason),
    })
}

/// The last feedback job of a work.
struct LastJob {
    /// Its id.
    id: i64,
    /// Where it stands.
    state: AiState,
    /// Why the last provider failed.
    error: Option<String>,
    /// The model that wrote it.
    model_id: Option<String>,
    /// The language it was asked in.
    language: FeedbackLanguage,
    /// What the AI was shown.
    basis: Basis,
    /// Its result, once done.
    result: Option<Feedback>,
}

/// The last feedback job of attempt `id`; `None` when none was queued.
async fn last_job(connection: &mut PgConnection, id: i64) -> Result<Option<LastJob>, db::Error> {
    let Some(row) = sqlx::query!(
        "SELECT f.job_id, f.basis, f.language, j.status, j.error, j.result,
                (SELECT c.model_id FROM ai_calls c
                 WHERE c.job_id = j.id AND c.outcome = 'done' LIMIT 1) AS model_id
         FROM feedback_jobs f JOIN ai_jobs j ON j.id = f.job_id
         WHERE f.attempt_id = $1
         ORDER BY f.job_id DESC LIMIT 1",
        id
    )
    .fetch_optional(connection)
    .await?
    else {
        return Ok(None);
    };
    let state = match row.status.as_str() {
        "pending" => AiState::Queued,
        "running" => AiState::Working,
        "done" => AiState::Done,
        _ => AiState::Failed,
    };
    let language = FeedbackLanguage::parse(&row.language)
        .ok_or_else(|| format!("unknown language {}", row.language))?;
    Ok(Some(LastJob {
        id: row.job_id,
        state,
        error: row.error,
        model_id: row.model_id,
        language,
        basis: serde_json::from_value(row.basis)?,
        result: row.result.map(serde_json::from_value).transpose()?,
    }))
}

/// The feedback the teacher approved for attempt `id`, with the basis of
/// its job; `None` when none was.
async fn approval(
    connection: &mut PgConnection,
    id: i64,
) -> Result<Option<(Feedback, Basis)>, db::Error> {
    let row = sqlx::query!(
        "SELECT a.feedback, f.basis FROM feedback_approvals a
         JOIN feedback_jobs f ON f.job_id = a.job_id
         WHERE a.attempt_id = $1",
        id
    )
    .fetch_optional(connection)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    Ok(Some((
        serde_json::from_value(row.feedback)?,
        serde_json::from_value(row.basis)?,
    )))
}

/// The feedback by skill on a work, for its page and its report.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FeedbackWork {
    /// Every question that counts has its marks: the AI can write about
    /// the work.
    pub complete: bool,
    /// Where the AI's last job stands; `off` when none was queued.
    pub ai: AiState,
    /// The model that wrote the last text.
    pub model_id: Option<String>,
    /// Why the last provider failed, when every one did.
    pub error: Option<String>,
    /// The language the last job was asked in.
    pub language: Option<FeedbackLanguage>,
    /// The AI's last text, for the teacher to approve.
    pub draft: Option<Feedback>,
    /// The work's marks or answers changed since the AI's last job: its
    /// text may say what no longer holds, and the teacher asks again.
    pub stale: bool,
    /// The text the teacher approved, while it holds for the work as it
    /// is: what the report prints.
    pub approved: Option<Feedback>,
}

/// The feedback on attempt `id` (sat as `sat`), which is marked.
///
/// # Errors
///
/// Fails when the database fails or a stored result does not read.
pub(super) async fn feedback_work(
    connection: &mut PgConnection,
    id: i64,
    sat: &SatAttempt,
) -> Result<FeedbackWork, db::Error> {
    let now = current_basis(connection, id, sat).await?;
    let approved = (approval(connection, id).await?)
        .filter(|(_, basis)| now.as_ref() == Some(basis))
        .map(|(feedback, _)| feedback);
    let complete = now.is_some();
    let Some(last) = last_job(connection, id).await? else {
        return Ok(FeedbackWork {
            complete,
            ai: AiState::Off,
            model_id: None,
            error: None,
            language: None,
            draft: None,
            stale: false,
            approved,
        });
    };
    Ok(FeedbackWork {
        complete,
        ai: last.state,
        model_id: last.model_id,
        error: (last.state == AiState::Failed)
            .then_some(last.error)
            .flatten(),
        language: Some(last.language),
        draft: last.result,
        stale: now.as_ref() != Some(&last.basis),
        approved,
    })
}

/// Queues a new job for attempt `id` (sat as `sat`), asked for by
/// `teacher`, when every question that counts has its marks and the last
/// job failed or wrote about the work as it was; or when no job was
/// queued. Whether it did.
async fn ask_again(
    connection: &mut PgConnection,
    id: i64,
    sat: &SatAttempt,
    teacher: i64,
) -> Result<bool, db::Error> {
    let Some(now) = current_basis(connection, id, sat).await? else {
        return Ok(false);
    };
    let due = match last_job(connection, id).await? {
        None => true,
        Some(last) => match last.state {
            AiState::Failed => true,
            AiState::Done => last.basis != now,
            AiState::Off | AiState::Queued | AiState::Working => false,
        },
    };
    if due {
        ask(connection, id, &now, Some(teacher)).await?;
    }
    Ok(due)
}

/// Stores `feedback` as approved by `teacher` for attempt `id` (sat as
/// `sat`), when the AI's last job is done and wrote about the work as it
/// is, and `feedback` is on its skills within the limits. Whether it did.
async fn approve(
    connection: &mut PgConnection,
    id: i64,
    sat: &SatAttempt,
    feedback: &Feedback,
    teacher: i64,
) -> Result<bool, db::Error> {
    let Some(now) = current_basis(connection, id, sat).await? else {
        return Ok(false);
    };
    let Some(last) = last_job(connection, id).await? else {
        return Ok(false);
    };
    if last.state != AiState::Done || last.basis != now {
        return Ok(false);
    }
    let Ok(feedback) = check(&now.skill_names(), &serde_json::to_value(feedback)?) else {
        return Ok(false);
    };
    sqlx::query!(
        "INSERT INTO feedback_approvals (attempt_id, job_id, feedback, teacher_id, approved_at)
         VALUES ($1, $2, $3, $4, now())
         ON CONFLICT (attempt_id) DO UPDATE
             SET job_id = EXCLUDED.job_id, feedback = EXCLUDED.feedback,
                 teacher_id = EXCLUDED.teacher_id, approved_at = EXCLUDED.approved_at",
        id,
        last.id,
        serde_json::to_value(&feedback)?,
        teacher
    )
    .execute(connection)
    .await?;
    Ok(true)
}

/// What the teacher does with the feedback.
#[derive(Debug)]
enum Action {
    /// Approves this text for the report.
    Approve(Feedback),
    /// Asks the AI again.
    Ask,
}

/// Approves the feedback on a work for the report, as the teacher edited
/// it.
#[utoipa::path(
    put,
    path = "/api/assignments/{id}/students/{student_id}/feedback",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
    ),
    request_body = Feedback,
    responses(
        (status = OK, description = "Approved: the work", body = Work),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "The student has not started the test"),
        (status = CONFLICT, description = "Not marked: the student answers"),
        (status = UNPROCESSABLE_ENTITY, description = "No text of the AI on the work as it is, or the text is not on its skills within the limits"),
    ),
)]
async fn approve_feedback(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id)): Path<(i64, i64)>,
    Json(feedback): Json<Feedback>,
) -> Result<Json<Work>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    apply(
        &state,
        (id, student_id),
        teacher.id,
        Action::Approve(feedback),
    )
    .await
}

/// Asks the AI to write the feedback on a work again: after every provider
/// failed, once the marks changed, or when none was asked for.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/students/{student_id}/feedback/ai",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
    ),
    responses(
        (status = OK, description = "Queued: the work", body = Work),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "The student has not started the test"),
        (status = CONFLICT, description = "Not marked: the student answers"),
        (status = UNPROCESSABLE_ENTITY, description = "A task waits for marks, a job is queued, or the last text holds"),
    ),
)]
async fn ask_feedback(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id)): Path<(i64, i64)>,
) -> Result<Json<Work>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    apply(&state, (id, student_id), teacher.id, Action::Ask).await
}

/// Does `action` of `teacher` on the work of student `of.1` at test `of.0`
/// and answers with the work.
async fn apply(
    state: &AppState,
    of: (i64, i64),
    teacher: i64,
    action: Action,
) -> Result<Json<Work>, StatusCode> {
    let applied = change(state, of, teacher, &action)
        .await
        .map_err(|error| internal_error("change the feedback", &*error))?;
    let attempt = applied?;
    let what = match action {
        Action::Approve(_) => "feedback approved",
        Action::Ask => "feedback asked of the AI again",
    };
    tracing::info!(assignment = of.0, student = of.1, teacher, "{what}");
    let mut connection =
        (state.pool.acquire().await).map_err(|error| internal_error("read a work", &error))?;
    read_work(&mut connection, attempt)
        .await
        .map_err(|error| internal_error("read a work", &*error))?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// Does `action` in one transaction with the attempt's row held; the
/// attempt, or the status of the refusal.
async fn change(
    state: &AppState,
    of: (i64, i64),
    teacher: i64,
    action: &Action,
) -> Result<Result<i64, StatusCode>, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let changed = change_in(&mut transaction, of, teacher, action).await?;
    if changed.is_ok() {
        transaction.commit().await?;
    }
    Ok(changed)
}

/// Approves `feedback` by `teacher` on the work of student `of.1` at test
/// `of.0` in the caller's transaction, which commits it: the attempt, or
/// the status of the refusal (`NOT_FOUND`: not started; `CONFLICT`: not
/// marked; `UNPROCESSABLE_ENTITY`: no text of the AI on the work as it is,
/// or the text is not on its skills within the limits).
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn approve_in(
    connection: &mut PgConnection,
    of: (i64, i64),
    teacher: i64,
    feedback: Feedback,
) -> Result<Result<i64, StatusCode>, db::Error> {
    change_in(connection, of, teacher, &Action::Approve(feedback)).await
}

/// Does `action` in the caller's transaction with the attempt's row held;
/// the attempt, or the status of the refusal.
async fn change_in(
    connection: &mut PgConnection,
    (id, student_id): (i64, i64),
    teacher: i64,
    action: &Action,
) -> Result<Result<i64, StatusCode>, db::Error> {
    let Some(attempt) = attempt_of(connection, id, student_id).await? else {
        return Ok(Err(StatusCode::NOT_FOUND));
    };
    let Some((time, _)) = locked_time(connection, attempt, true).await? else {
        return Ok(Err(StatusCode::NOT_FOUND));
    };
    if marked_stop(connection, attempt, time).await?.is_none() {
        return Ok(Err(StatusCode::CONFLICT));
    }
    let sat = job::sat_attempt(connection, attempt).await?;
    let applied = match action {
        Action::Approve(feedback) => approve(connection, attempt, &sat, feedback, teacher).await?,
        Action::Ask => ask_again(connection, attempt, &sat, teacher).await?,
    };
    if !applied {
        return Ok(Err(StatusCode::UNPROCESSABLE_ENTITY));
    }
    Ok(Ok(attempt))
}
