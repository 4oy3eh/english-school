//! Editing the draft of an exam, one change at a time so the editor can
//! save as the teacher types: the title, level and year; a section's title,
//! skill and stimulus; an item; adding, removing and reordering sections
//! and items.
//!
//! Every change is checked for its shape only (the content types). What
//! stops a draft from being published (a broken answer key, a missing
//! picture) is listed with the exam (`Exam::problems`), so a half-finished
//! item is saved rather than lost. Fields the server does not know yet
//! (spelling rules, replay limits) are kept on a changed item or stimulus
//! while its kind stays the same.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    content::{Level, ReportedSkill, Skill, Stimulus, to_text},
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

/// A section of a draft without its items.
#[derive(Deserialize, ToSchema)]
struct SectionContent {
    /// Title, such as "Listening Part 2".
    title: String,
    /// The skill of the paper it belongs to.
    skill: Skill,
    /// The skill its marks are reported under, when not its paper's.
    reported_skill: Option<ReportedSkill>,
    /// What the items refer to.
    stimulus: Stimulus,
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

/// Logs a failed database call of an edit and answers `500`.
fn db_failed(error: &sqlx::Error) -> StatusCode {
    internal_error("edit exam draft", error)
}

/// `new` as it is stored over `stored`: the fields of `stored` that `new`
/// does not have are kept while their kind (the value of `tag`) is the
/// same.
fn merged(stored: Option<Value>, new: Value, tag: &str) -> Value {
    match (stored, new) {
        (Some(Value::Object(mut old)), Value::Object(new)) if old.get(tag) == new.get(tag) => {
            old.extend(new);
            Value::Object(old)
        }
        (_, new) => new,
    }
}

/// `value` as JSON; `500` if it cannot be (it always can).
fn to_json(value: &impl serde::Serialize) -> Result<Value, StatusCode> {
    serde_json::to_value(value).map_err(|error| internal_error("edit exam draft", &error))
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
        .map_err(|error| db_failed(&error))?;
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
    let (skill, reported, stimulus) = section_columns(&section, None)?;
    edit_draft(&state, id, "add exam section", async |connection, draft| {
        let section = sqlx::query_scalar!(
            "INSERT INTO exam_sections (version_id, position, title, skill, reported_skill, stimulus)
             VALUES ($1, (SELECT count(*)::int FROM exam_sections WHERE version_id = $1),
                     $2, $3, $4, $5)
             RETURNING id",
            draft,
            section.title.trim(),
            skill,
            reported,
            stimulus
        )
        .fetch_one(connection)
        .await
        .map_err(|error| db_failed(&error))?;
        Ok((StatusCode::CREATED, Json(Created { id: section })))
    })
    .await
}

/// The stored columns of `section`: skill, reported skill and stimulus, the
/// stimulus merged over the `stored` one.
fn section_columns(
    section: &SectionContent,
    stored: Option<Value>,
) -> Result<(String, Option<String>, Value), StatusCode> {
    let text = |error: serde_json::Error| internal_error("edit exam section", &error);
    let skill = to_text(&section.skill).map_err(text)?;
    let reported = (section.reported_skill.as_ref())
        .map(to_text)
        .transpose()
        .map_err(text)?;
    Ok((
        skill,
        reported,
        merged(stored, to_json(&section.stimulus)?, "kind"),
    ))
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
        let stored = sqlx::query_scalar!(
            "SELECT stimulus FROM exam_sections WHERE id = $1 AND version_id = $2",
            section_id,
            draft
        )
        .fetch_optional(&mut *connection)
        .await
        .map_err(|error| db_failed(&error))?
        .ok_or(StatusCode::NOT_FOUND)?;
        let (skill, reported, stimulus) = section_columns(&section, Some(stored))?;
        sqlx::query!(
            "UPDATE exam_sections SET title = $2, skill = $3, reported_skill = $4, stimulus = $5
             WHERE id = $1",
            section_id,
            section.title.trim(),
            skill,
            reported,
            stimulus
        )
        .execute(connection)
        .await
        .map_err(|error| db_failed(&error))?;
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
            let position = sqlx::query_scalar!(
                "DELETE FROM exam_sections WHERE id = $1 AND version_id = $2 RETURNING position",
                section_id,
                draft
            )
            .fetch_optional(&mut *connection)
            .await
            .map_err(|error| db_failed(&error))?
            .ok_or(StatusCode::NOT_FOUND)?;
            sqlx::query!(
                "UPDATE exam_sections SET position = position - 1
             WHERE version_id = $1 AND position > $2",
                draft,
                position
            )
            .execute(connection)
            .await
            .map_err(|error| db_failed(&error))?;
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
            let ids =
                sqlx::query_scalar!("SELECT id FROM exam_sections WHERE version_id = $1", draft)
                    .fetch_all(&mut *connection)
                    .await
                    .map_err(|error| db_failed(&error))?;
            check_order(&ids, &order)?;
            sqlx::query!(
                "UPDATE exam_sections s SET position = (o.number - 1)::int
             FROM unnest($1::bigint[]) WITH ORDINALITY AS o(id, number)
             WHERE s.id = o.id",
                &order
            )
            .execute(connection)
            .await
            .map_err(|error| db_failed(&error))?;
            Ok(StatusCode::NO_CONTENT)
        },
    )
    .await
}

/// `422` unless `order` names each of `ids` once.
fn check_order(ids: &[i64], order: &[i64]) -> Result<(), StatusCode> {
    let mut given = order.to_vec();
    given.sort_unstable();
    let mut wanted = ids.to_vec();
    wanted.sort_unstable();
    if given == wanted {
        Ok(())
    } else {
        Err(StatusCode::UNPROCESSABLE_ENTITY)
    }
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
    let content = to_json(&item)?;
    edit_draft(&state, id, "add exam item", async |connection, draft| {
        let item = sqlx::query_scalar!(
            "INSERT INTO exam_items (section_id, position, content)
             SELECT s.id, (SELECT count(*)::int FROM exam_items WHERE section_id = s.id), $3
             FROM exam_sections s WHERE s.id = $1 AND s.version_id = $2
             RETURNING id",
            section_id,
            draft,
            content
        )
        .fetch_optional(connection)
        .await
        .map_err(|error| db_failed(&error))?
        .ok_or(StatusCode::NOT_FOUND)?;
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
        let stimulus = sqlx::query_scalar!(
            "SELECT stimulus FROM exam_sections WHERE id = $1 AND version_id = $2",
            section_id,
            draft
        )
        .fetch_optional(&mut *connection)
        .await
        .map_err(|error| db_failed(&error))?
        .ok_or(StatusCode::NOT_FOUND)?;
        let stimulus: Stimulus = serde_json::from_value(stimulus)
            .map_err(|error| internal_error("order exam items", &error))?;
        if stimulus.fixes_item_order() {
            return Err(StatusCode::CONFLICT);
        }
        let ids = sqlx::query_scalar!(
            "SELECT id FROM exam_items WHERE section_id = $1",
            section_id
        )
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| db_failed(&error))?;
        check_order(&ids, &order)?;
        sqlx::query!(
            "UPDATE exam_items i SET position = (o.number - 1)::int
             FROM unnest($1::bigint[]) WITH ORDINALITY AS o(id, number)
             WHERE i.id = o.id",
            &order
        )
        .execute(connection)
        .await
        .map_err(|error| db_failed(&error))?;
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
    let content = to_json(&item)?;
    edit_draft(&state, id, "set exam item", async |connection, draft| {
        let stored = sqlx::query_scalar!(
            "SELECT i.content FROM exam_items i JOIN exam_sections s ON s.id = i.section_id
             WHERE i.id = $1 AND s.version_id = $2",
            item_id,
            draft
        )
        .fetch_optional(&mut *connection)
        .await
        .map_err(|error| db_failed(&error))?
        .ok_or(StatusCode::NOT_FOUND)?;
        sqlx::query!(
            "UPDATE exam_items SET content = $2 WHERE id = $1",
            item_id,
            merged(Some(stored), content, "item_type")
        )
        .execute(connection)
        .await
        .map_err(|error| db_failed(&error))?;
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
        let removed = sqlx::query!(
            "DELETE FROM exam_items i USING exam_sections s
             WHERE i.id = $1 AND s.id = i.section_id AND s.version_id = $2
             RETURNING i.section_id, i.position",
            item_id,
            draft
        )
        .fetch_optional(&mut *connection)
        .await
        .map_err(|error| db_failed(&error))?
        .ok_or(StatusCode::NOT_FOUND)?;
        sqlx::query!(
            "UPDATE exam_items SET position = position - 1 WHERE section_id = $1 AND position > $2",
            removed.section_id,
            removed.position
        )
        .execute(connection)
        .await
        .map_err(|error| db_failed(&error))?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::{check_order, merged};
    use serde_json::json;

    #[test]
    fn unknown_fields_stay_while_the_kind_does() {
        let stored = json!({ "item_type": "gap_fill", "prompt": "a", "spelling": "strict" });
        let same = merged(
            Some(stored.clone()),
            json!({ "item_type": "gap_fill", "prompt": "b" }),
            "item_type",
        );
        assert_eq!(
            same,
            json!({ "item_type": "gap_fill", "prompt": "b", "spelling": "strict" })
        );
        let other = merged(
            Some(stored),
            json!({ "item_type": "matching", "prompt": "b" }),
            "item_type",
        );
        assert_eq!(other, json!({ "item_type": "matching", "prompt": "b" }));
    }

    #[test]
    fn an_order_names_every_id_once() {
        assert!(check_order(&[3, 1, 2], &[2, 3, 1]).is_ok());
        assert!(check_order(&[3, 1, 2], &[2, 3]).is_err());
        assert!(check_order(&[3, 1], &[3, 3]).is_err());
    }
}
