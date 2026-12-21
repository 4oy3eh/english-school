//! Teacher routes that change an exam in the bank: unpublish it, delete it
//! when no student has answered it, and set the minutes of its papers.
//! Changing its content is in `edit`, its versions in `versions`.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    content::{Level, Skill, from_text, to_text},
    internal_error,
    papers::{PaperMinutes, check_minutes, papers_of},
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    login,
};

/// The routes that change an exam, with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(unpublish_exam))
        .routes(routes!(delete_exam))
        .routes(routes!(set_paper_minutes))
}

/// Takes a published exam away from students: its published version is
/// retired until a teacher publishes the exam again. An exam with nothing
/// published stays as it is.
#[utoipa::path(
    post,
    path = "/api/exams/{id}/unpublish",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = NO_CONTENT, description = "Nothing of the exam is published"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
        (status = CONFLICT, description = "A lesson on the exam is open"),
    ),
)]
async fn unpublish_exam(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    if state.lessons.exam_in_use(id) {
        return Err(StatusCode::CONFLICT);
    }
    let failed = |error: sqlx::Error| internal_error("unpublish exam", &error);
    let found = sqlx::query_scalar!(
        r#"WITH retired AS (
               UPDATE exam_versions SET state = 'retired'
               WHERE exam_id = $1 AND state = 'published')
           SELECT 1 AS "one!" FROM exams WHERE id = $1"#,
        id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(failed)?;
    if found.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    tracing::info!(exam = id, teacher = teacher.id, "exam unpublished");
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes an exam with its versions, sections, items, pictures and
/// recordings. Refused once a student answered any item of any version: answers are events
/// that analytics and history are built on (domain rule 3); and while a
/// test uses it (the foreign key of `assignments`).
#[utoipa::path(
    delete,
    path = "/api/exams/{id}",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = NO_CONTENT, description = "The exam is deleted"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
        (status = CONFLICT, description = "Students answered it, a test uses it, or a lesson on it is open"),
    ),
)]
async fn delete_exam(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    if state.lessons.exam_in_use(id) {
        return Err(StatusCode::CONFLICT);
    }
    let failed = |error: sqlx::Error| internal_error("delete exam", &error);
    let assets = sqlx::query!(
        "SELECT id, extension FROM exam_assets WHERE exam_id = $1",
        id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(failed)?;
    // An answer saved meanwhile still refers to an item, so the delete fails
    // on the foreign key instead of taking the answer with it.
    let deleted = sqlx::query_scalar!(
        "DELETE FROM exams e WHERE id = $1 AND NOT EXISTS (
             SELECT 1 FROM answer_events a
             JOIN exam_items i ON i.id = a.exam_item_id
             JOIN exam_sections s ON s.id = i.section_id
             JOIN exam_versions v ON v.id = s.version_id
             WHERE v.exam_id = e.id)
         RETURNING id",
        id
    )
    .fetch_optional(&state.pool)
    .await;
    match deleted {
        Ok(Some(_)) => {}
        Ok(None) => return Err(missing_or_answered(&state, id).await?),
        Err(sqlx::Error::Database(error)) if error.is_foreign_key_violation() => {
            return Err(StatusCode::CONFLICT);
        }
        Err(error) => return Err(failed(error)),
    }
    for asset in assets {
        let path = (state.assets_dir).join(format!("{}.{}", asset.id, asset.extension));
        if let Err(error) = tokio::fs::remove_file(&path).await {
            tracing::warn!(%error, path = %path.display(), "delete exam: cannot remove an asset");
        }
    }
    tracing::info!(exam = id, teacher = teacher.id, "exam deleted");
    Ok(StatusCode::NO_CONTENT)
}

/// Why exam `id` was not deleted: `404` when it does not exist, else `409`
/// (students answered it).
async fn missing_or_answered(state: &AppState, id: i64) -> Result<StatusCode, StatusCode> {
    let exists = sqlx::query_scalar!(r#"SELECT 1 AS "one!" FROM exams WHERE id = $1"#, id)
        .fetch_optional(&state.pool)
        .await
        .map_err(|error| internal_error("delete exam", &error))?;
    Ok(if exists.is_some() {
        StatusCode::CONFLICT
    } else {
        StatusCode::NOT_FOUND
    })
}

/// Sets the minutes of every paper of an exam's current version; the whole
/// test takes their sum. A published exam may change too: the minutes are
/// how it is run, not its content, so they belong to the exam.
#[utoipa::path(
    put,
    path = "/api/exams/{id}/papers",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    request_body = Vec<PaperMinutes>,
    responses(
        (status = NO_CONTENT, description = "The minutes are set"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
        (status = UNPROCESSABLE_ENTITY, description = "Not every paper of the exam once, or minutes outside 1–600"),
    ),
)]
async fn set_paper_minutes(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(minutes): Json<Vec<PaperMinutes>>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let failed = |error: &dyn std::fmt::Display| internal_error("set paper minutes", error);
    let current = sqlx::query!(
        r#"SELECT v.level, array_agg(s.skill ORDER BY s.position) FILTER (WHERE s.id IS NOT NULL)
                  AS skills
           FROM exam_versions v LEFT JOIN exam_sections s ON s.version_id = v.id
           WHERE v.id = (SELECT id FROM exam_versions WHERE exam_id = $1
                         ORDER BY number DESC LIMIT 1)
           GROUP BY v.id"#,
        id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| failed(&error))?
    .ok_or(StatusCode::NOT_FOUND)?;
    let level: Level = from_text(&current.level).map_err(|error| failed(&error))?;
    let skills = (current.skills.unwrap_or_default().iter())
        .map(|skill| from_text::<Skill>(skill))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| failed(&error))?;
    check_minutes(&papers_of(level, skills), &minutes)
        .map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)?;
    let mut transaction = state.pool.begin().await.map_err(|error| failed(&error))?;
    for each in &minutes {
        let paper = to_text(&each.paper).map_err(|error| failed(&error))?;
        sqlx::query!(
            "INSERT INTO exam_papers (exam_id, paper, minutes) VALUES ($1, $2, $3)
             ON CONFLICT (exam_id, paper) DO UPDATE SET minutes = excluded.minutes",
            id,
            paper,
            i16::try_from(each.minutes).unwrap_or(i16::MAX)
        )
        .execute(&mut *transaction)
        .await
        .map_err(|error| failed(&error))?;
    }
    transaction.commit().await.map_err(|error| failed(&error))?;
    tracing::info!(exam = id, teacher = teacher.id, "paper minutes set");
    Ok(StatusCode::NO_CONTENT)
}
