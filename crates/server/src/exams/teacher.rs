//! Teacher routes: the exams, one exam with its answer key (the preview),
//! publishing a draft, and the exam's pictures and recordings.

use axum::{
    Json,
    extract::{Path, Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    content::{Level, Status, from_text},
    exam::{Exam, load_exam, load_papers},
    internal_error,
    papers::PaperMinutes,
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    login,
};

/// The teacher routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_exams))
        .routes(routes!(get_exam))
        .routes(routes!(publish_exam))
        .routes(routes!(get_asset))
}

/// An exam in the list.
#[derive(Serialize, ToSchema)]
struct ExamSummary {
    /// Exam id.
    id: i64,
    /// Title, as imported.
    title: String,
    /// Cambridge level.
    level: Level,
    /// Draft or published.
    status: Status,
    /// The year of the paper, when known.
    year: Option<i16>,
    /// The papers with their minutes, in Cambridge order.
    papers: Vec<PaperMinutes>,
    /// Number of sections.
    sections: i64,
    /// Whether a student answered any of its items; such an exam is never
    /// deleted.
    answered: bool,
}

/// Every exam of the school, newest first.
#[utoipa::path(
    get,
    path = "/api/exams",
    tag = TAG,
    responses(
        (status = OK, description = "All exams", body = Vec<ExamSummary>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn list_exams(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<ExamSummary>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let rows = sqlx::query!(
        r#"SELECT e.id, e.title, e.level, e.status, e.year,
                  (SELECT count(*) FROM exam_sections WHERE exam_id = e.id) AS "sections!",
                  EXISTS (SELECT 1 FROM answer_events a
                          JOIN exam_items i ON i.id = a.exam_item_id
                          JOIN exam_sections s ON s.id = i.section_id
                          WHERE s.exam_id = e.id) AS "answered!"
           FROM exams e
           ORDER BY e.id DESC"#
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("list exams", &error))?;
    let mut papers = load_papers(&state.pool, None)
        .await
        .map_err(|error| internal_error("list exams", &*error))?;
    rows.into_iter()
        .map(|row| {
            Ok(ExamSummary {
                id: row.id,
                title: row.title,
                level: from_text(&row.level)?,
                status: from_text(&row.status)?,
                year: row.year,
                papers: papers.remove(&row.id).unwrap_or_default(),
                sections: row.sections,
                answered: row.answered,
            })
        })
        .collect::<Result<_, serde_json::Error>>()
        .map(Json)
        .map_err(|error| internal_error("list exams", &error))
}

/// One exam for the teacher's preview: what students will see, plus the
/// answers.
#[utoipa::path(
    get,
    path = "/api/exams/{id}",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = OK, description = "The exam", body = Exam),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
    ),
)]
async fn get_exam(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Exam>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    load_exam(&state.pool, id)
        .await
        .map_err(|error| internal_error("get exam", &error))?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// Publishes a draft after the teacher's preview: from now on students can
/// get it.
#[utoipa::path(
    post,
    path = "/api/exams/{id}/publish",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = NO_CONTENT, description = "The exam is published"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
        (status = CONFLICT, description = "The exam is published already"),
    ),
)]
async fn publish_exam(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let failed = |error: sqlx::Error| internal_error("publish exam", &error);
    // Only a draft changes, so the first approver is never overwritten.
    let published = sqlx::query!(
        "UPDATE exams SET status = 'published', published_by = $2, published_at = now()
         WHERE id = $1 AND status = 'draft'",
        id,
        teacher.id
    )
    .execute(&state.pool)
    .await
    .map_err(failed)?;
    if published.rows_affected() == 1 {
        tracing::info!(exam = id, teacher = teacher.id, "exam published");
        return Ok(StatusCode::NO_CONTENT);
    }
    let exists = sqlx::query_scalar!(r#"SELECT 1 AS "one!" FROM exams WHERE id = $1"#, id)
        .fetch_optional(&state.pool)
        .await
        .map_err(failed)?;
    Err(if exists.is_some() {
        StatusCode::CONFLICT
    } else {
        StatusCode::NOT_FOUND
    })
}

/// A picture or recording of an exam, for teachers and for the students of
/// an open lesson room on it. Range requests are answered, so the audio
/// player can seek.
#[utoipa::path(
    get,
    path = "/api/exams/{id}/assets/{name}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Exam id"),
        ("name" = String, Path, description = "Asset id, as the stimulus and items name it"),
    ),
    responses(
        (status = OK, description = "The file", content_type = "application/octet-stream", body = Vec<u8>),
        (status = PARTIAL_CONTENT, description = "The requested range of the file"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Neither a teacher nor in a lesson on this exam"),
        (status = NOT_FOUND, description = "No such exam or asset"),
    ),
)]
async fn get_asset(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, name)): Path<(i64, String)>,
    request: Request,
) -> Result<Response, StatusCode> {
    // A teacher, or a student in an open lesson room on this exam.
    let user = auth.user().await.ok_or(StatusCode::UNAUTHORIZED)?;
    if user.role != Role::Teacher && !state.lessons.student_sees_exam(user.id, id) {
        return Err(StatusCode::FORBIDDEN);
    }
    let asset = sqlx::query!(
        "SELECT id, extension FROM exam_assets WHERE exam_id = $1 AND name = $2",
        id,
        name
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| internal_error("get exam asset", &error))?
    .ok_or(StatusCode::NOT_FOUND)?;
    let path = state
        .assets_dir
        .join(format!("{}.{}", asset.id, asset.extension));
    match ServeFile::new(path).oneshot(request).await {
        Ok(response) => Ok(response.into_response()),
        Err(never) => match never {},
    }
}
