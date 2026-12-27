//! Editing the draft of an exam, one change at a time so the editor can
//! save as the teacher types: the title, level and year; a section's title,
//! skill and stimulus; an item; adding, removing and reordering sections
//! and items.
//!
//! The changes themselves are in `draft.rs`, shared with Claude Code's
//! `edit_exam_draft`; here are the routes, each in one transaction with the
//! draft locked.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    content::{Level, to_text},
    draft::{self, EditError, SectionContent},
    internal_error,
    item::Item,
    versions::Created,
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    login,
};

/// The editing routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(set_meta))
        .routes(routes!(add_section))
        .routes(routes!(set_section, delete_section))
        .routes(routes!(order_sections))
        .routes(routes!(add_item))
        .routes(routes!(order_items))
        .routes(routes!(set_item, delete_item))
}

/// The title, level and year of a draft.
#[derive(Deserialize, ToSchema)]
struct ExamMeta {
    /// Title; not blank.
    title: String,
    /// Cambridge level.
    level: Level,
    /// The year of the paper, 1900–2099, when known.
    year: Option<i16>,
}

/// The status of `error`: `404`, `409`, `422`, or `500` logged.
fn status(error: EditError) -> StatusCode {
    match error {
        EditError::NotFound => StatusCode::NOT_FOUND,
        EditError::FixedOrder => StatusCode::CONFLICT,
        EditError::BadOrder => StatusCode::UNPROCESSABLE_ENTITY,
        EditError::Failed(error) => internal_error("edit exam draft", &*error),
    }
}

/// Runs `edit` on the draft of exam `exam` in one transaction, with the
/// draft locked so that changes and publishing go one at a time. `edit`
/// gets the draft's version id. `404` when the exam does not exist, `409`
/// when it has no draft.
async fn edit_draft<T>(
    state: &AppState,
    exam: i64,
    operation: &str,
    edit: impl AsyncFnOnce(&mut PgConnection, i64) -> Result<T, StatusCode>,
) -> Result<T, StatusCode> {
    let failed = |error: sqlx::Error| internal_error(operation, &error);
    let mut transaction = state.pool.begin().await.map_err(failed)?;
    let draft = sqlx::query_scalar!(
        "SELECT id FROM exam_versions WHERE exam_id = $1 AND state = 'draft' FOR UPDATE",
        exam
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(failed)?;
    let Some(draft) = draft else {
        let exists = sqlx::query_scalar!(r#"SELECT 1 AS "one!" FROM exams WHERE id = $1"#, exam)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(failed)?;
        return Err(if exists.is_some() {
            StatusCode::CONFLICT
        } else {
            StatusCode::NOT_FOUND
        });
    };
    let result = edit(&mut transaction, draft).await?;
    transaction.commit().await.map_err(failed)?;
    Ok(result)
}

/// Sets the title, level and year of the draft.
#[utoipa::path(
    put,
    path = "/api/exams/{id}/draft",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    request_body = ExamMeta,
    responses(
        (status = NO_CONTENT, description = "Saved"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
        (status = CONFLICT, description = "The exam has no draft"),
        (status = UNPROCESSABLE_ENTITY, description = "A blank title or a year outside 1900–2099"),
    ),
)]
async fn set_meta(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(meta): Json<ExamMeta>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let title = meta.title.trim();
    if title.is_empty() || meta.year.is_some_and(|year| !(1900..=2099).contains(&year)) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let level = to_text(&meta.level).map_err(|error| internal_error("set exam meta", &error))?;
    edit_draft(&state, id, "set exam meta", async |connection, draft| {
        sqlx::query!(
            "UPDATE exam_versions SET title = $2, level = $3, year = $4 WHERE id = $1",
            draft,
            title,
            level,
            meta.year
        )
        .execute(connection)
        .await
        .map_err(|error| status(error.into()))?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// Adds a section without items at the end of the draft.
#[utoipa::path(
    post,
    path = "/api/exams/{id}/draft/sections",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    request_body = SectionContent,
    responses(
        (status = CREATED, description = "The new section", body = Created),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
        (status = CONFLICT, description = "The exam has no draft"),
    ),
)]
async fn add_section(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(section): Json<SectionContent>,
) -> Result<(StatusCode, Json<Created>), StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    edit_draft(&state, id, "add exam section", async |connection, draft| {
        let section = draft::add_section(connection, draft, &section)
            .await
            .map_err(status)?;
        Ok((StatusCode::CREATED, Json(Created { id: section })))
    })
    .await
}

/// Sets the title, skill and stimulus of a section of the draft.
#[utoipa::path(
    put,
    path = "/api/exams/{id}/draft/sections/{section_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Exam id"),
        ("section_id" = i64, Path, description = "Section id in the draft"),
    ),
    request_body = SectionContent,
    responses(
        (status = NO_CONTENT, description = "Saved"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam, or no such section in its draft"),
        (status = CONFLICT, description = "The exam has no draft"),
    ),
)]
async fn set_section(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, section_id)): Path<(i64, i64)>,
    Json(section): Json<SectionContent>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    edit_draft(&state, id, "set exam section", async |connection, draft| {
        (draft::set_section(connection, draft, section_id, &section).await).map_err(status)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// Removes a section of the draft with its items.
#[utoipa::path(
    delete,
    path = "/api/exams/{id}/draft/sections/{section_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Exam id"),
        ("section_id" = i64, Path, description = "Section id in the draft"),
    ),
    responses(
        (status = NO_CONTENT, description = "Removed"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam, or no such section in its draft"),
        (status = CONFLICT, description = "The exam has no draft"),
    ),
)]
async fn delete_section(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, section_id)): Path<(i64, i64)>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    edit_draft(
        &state,
        id,
        "delete exam section",
        async |connection, draft| {
            (draft::delete_section(connection, draft, section_id).await).map_err(status)?;
            Ok(StatusCode::NO_CONTENT)
        },
    )
    .await
}

/// Puts the sections of the draft in the order given.
#[utoipa::path(
    put,
    path = "/api/exams/{id}/draft/order",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    request_body(content = Vec<i64>, description = "Every section id of the draft once, in the new order"),
    responses(
        (status = NO_CONTENT, description = "Saved"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
        (status = CONFLICT, description = "The exam has no draft"),
        (status = UNPROCESSABLE_ENTITY, description = "Not every section of the draft once"),
    ),
)]
async fn order_sections(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(order): Json<Vec<i64>>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    edit_draft(
        &state,
        id,
        "order exam sections",
        async |connection, draft| {
            (draft::order_sections(connection, draft, &order).await).map_err(status)?;
            Ok(StatusCode::NO_CONTENT)
        },
    )
    .await
}

/// Adds an item at the end of a section of the draft.
#[utoipa::path(
    post,
    path = "/api/exams/{id}/draft/sections/{section_id}/items",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Exam id"),
        ("section_id" = i64, Path, description = "Section id in the draft"),
    ),
    request_body = Item,
    responses(
        (status = CREATED, description = "The new item", body = Created),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam, or no such section in its draft"),
        (status = CONFLICT, description = "The exam has no draft"),
    ),
)]
async fn add_item(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, section_id)): Path<(i64, i64)>,
    Json(item): Json<Item>,
) -> Result<(StatusCode, Json<Created>), StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let content = serde_json::to_value(&item).map_err(|error| status(error.into()))?;
    edit_draft(&state, id, "add exam item", async |connection, draft| {
        let item =
            (draft::add_item(connection, draft, section_id, &content).await).map_err(status)?;
        Ok((StatusCode::CREATED, Json(Created { id: item })))
    })
    .await
}

/// Puts the items of a section of the draft in the order given. Refused
/// where the stimulus numbers the items in its own order
/// ([`Stimulus::fixes_item_order`]).
#[utoipa::path(
    put,
    path = "/api/exams/{id}/draft/sections/{section_id}/order",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Exam id"),
        ("section_id" = i64, Path, description = "Section id in the draft"),
    ),
    request_body(content = Vec<i64>, description = "Every item id of the section once, in the new order"),
    responses(
        (status = NO_CONTENT, description = "Saved"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam, or no such section in its draft"),
        (status = CONFLICT, description = "The exam has no draft, or the stimulus fixes the order"),
        (status = UNPROCESSABLE_ENTITY, description = "Not every item of the section once"),
    ),
)]
async fn order_items(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, section_id)): Path<(i64, i64)>,
    Json(order): Json<Vec<i64>>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    edit_draft(&state, id, "order exam items", async |connection, draft| {
        (draft::order_items(connection, draft, section_id, &order).await).map_err(status)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// Sets an item of the draft: its question and answer key.
#[utoipa::path(
    put,
    path = "/api/exams/{id}/draft/items/{item_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Exam id"),
        ("item_id" = i64, Path, description = "Item id in the draft"),
    ),
    request_body = Item,
    responses(
        (status = NO_CONTENT, description = "Saved"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam, or no such item in its draft"),
        (status = CONFLICT, description = "The exam has no draft"),
    ),
)]
async fn set_item(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, item_id)): Path<(i64, i64)>,
    Json(item): Json<Item>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let content = serde_json::to_value(&item).map_err(|error| status(error.into()))?;
    edit_draft(&state, id, "set exam item", async |connection, draft| {
        (draft::set_item(connection, draft, item_id, content).await).map_err(status)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// Removes an item of the draft.
#[utoipa::path(
    delete,
    path = "/api/exams/{id}/draft/items/{item_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Exam id"),
        ("item_id" = i64, Path, description = "Item id in the draft"),
    ),
    responses(
        (status = NO_CONTENT, description = "Removed"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam, or no such item in its draft"),
        (status = CONFLICT, description = "The exam has no draft"),
    ),
)]
async fn delete_item(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, item_id)): Path<(i64, i64)>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    edit_draft(&state, id, "delete exam item", async |connection, draft| {
        (draft::delete_item(connection, draft, item_id).await).map_err(status)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}
