//! Teacher routes: the exams, one exam with its answer key (the preview),
//! publishing a draft, and the exam's pictures and recordings.

use std::collections::HashMap;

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
    content::{Item, Level, Skill, Status, Stimulus, from_text},
    internal_error,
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
    /// Number of sections.
    sections: i64,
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
        r#"SELECT e.id, e.title, e.level, e.status,
                  (SELECT count(*) FROM exam_sections WHERE exam_id = e.id) AS "sections!"
           FROM exams e
           ORDER BY e.id DESC"#
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("list exams", &error))?;
    rows.into_iter()
        .map(|row| {
            Ok(ExamSummary {
                id: row.id,
                title: row.title,
                level: from_text(&row.level)?,
                status: from_text(&row.status)?,
                sections: row.sections,
            })
        })
        .collect::<Result<_, serde_json::Error>>()
        .map(Json)
        .map_err(|error| internal_error("list exams", &error))
}

/// An exam with every section and item, answer key included.
#[derive(Serialize, ToSchema)]
struct Exam {
    /// Exam id.
    id: i64,
    /// Title, as imported.
    title: String,
    /// Cambridge level.
    level: Level,
    /// Draft or published.
    status: Status,
    /// The sections in exam order.
    sections: Vec<Section>,
}

/// A part of the exam: one stimulus and its items.
#[derive(Serialize, ToSchema)]
struct Section {
    /// Section id.
    id: i64,
    /// Title, such as "Listening Part 2".
    title: String,
    /// The paper it belongs to.
    skill: Skill,
    /// What the items refer to.
    stimulus: Stimulus,
    /// The items in order.
    items: Vec<ExamItem>,
}

/// An item with its id (answers will refer to it).
#[derive(Serialize, ToSchema)]
struct ExamItem {
    /// Item id.
    id: i64,
    /// The question and its answer key.
    item: Item,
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
    let row = sqlx::query!("SELECT title, level, status FROM exams WHERE id = $1", id)
        .fetch_optional(&state.pool)
        .await
        .map_err(|error| internal_error("get exam", &error))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let sections = load_sections(&state, id).await?;
    let (level, status) = from_text(&row.level)
        .and_then(|level| Ok((level, from_text(&row.status)?)))
        .map_err(|error| internal_error("get exam", &error))?;
    Ok(Json(Exam {
        id,
        title: row.title,
        level,
        status,
        sections,
    }))
}

/// The sections of exam `id` with their items, in order.
async fn load_sections(state: &AppState, id: i64) -> Result<Vec<Section>, StatusCode> {
    let failed = |error: &dyn std::fmt::Display| internal_error("get exam sections", error);
    let sections = sqlx::query!(
        "SELECT id, title, skill, stimulus FROM exam_sections WHERE exam_id = $1 ORDER BY position",
        id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| failed(&error))?;
    let items = sqlx::query!(
        "SELECT i.id, i.section_id, i.content
         FROM exam_items i JOIN exam_sections s ON s.id = i.section_id
         WHERE s.exam_id = $1
         ORDER BY i.section_id, i.position",
        id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| failed(&error))?;
    let mut by_section: HashMap<i64, Vec<ExamItem>> = HashMap::new();
    for row in items {
        let item = Item::parse(&row.content).map_err(|error| failed(&error))?;
        by_section
            .entry(row.section_id)
            .or_default()
            .push(ExamItem { id: row.id, item });
    }
    sections
        .into_iter()
        .map(|row| {
            Ok(Section {
                id: row.id,
                title: row.title,
                skill: from_text(&row.skill)?,
                stimulus: serde_json::from_value(row.stimulus)?,
                items: by_section.remove(&row.id).unwrap_or_default(),
            })
        })
        .collect::<Result<_, serde_json::Error>>()
        .map_err(|error| failed(&error))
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

/// A picture or recording of an exam. Range requests are answered, so the
/// audio player can seek.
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
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam or asset"),
    ),
)]
async fn get_asset(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, name)): Path<(i64, String)>,
    request: Request,
) -> Result<Response, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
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
