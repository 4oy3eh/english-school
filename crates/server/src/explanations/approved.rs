//! The approved explanations of an exam's items, for its preview: the text
//! last approved for each item's line, in the language it is shown in, and
//! whether it is stale (its question changed since the AI saw it).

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
    prompt::{Basis, Texts, basis, shown_language},
};
use crate::{
    AppState,
    ai::settings::{FeedbackLanguage, feedback_language},
    auth::{AuthSession, Role},
    db,
    exams::{Exam, Which, load_exam},
    login,
};

/// The teacher's route of the approved explanations.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(exam_explanations))
}

/// The approved explanation of an item.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ItemExplanation {
    /// The item, in the version the preview shows.
    pub item_id: i64,
    /// The language it is shown in: English from B2 up, else the school's.
    pub language: FeedbackLanguage,
    /// The text in that language.
    pub text: String,
    /// Every language's text.
    pub texts: Texts,
    /// The question changed since the AI saw it: the text may no longer
    /// fit.
    pub stale: bool,
}

/// The texts last approved for exam `exam`, by line, with the basis of the
/// draft each came from.
async fn approved_lines(
    connection: &mut PgConnection,
    exam: i64,
) -> Result<HashMap<i64, (Texts, Basis)>, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT ON (e.line) e.line, e.basis, r.approved AS "approved!"
           FROM explanation_jobs e JOIN explanation_reviews r ON r.job_id = e.job_id
           WHERE e.exam_id = $1 AND r.approved IS NOT NULL
           ORDER BY e.line, r.reviewed_at DESC, r.job_id DESC"#,
        exam
    )
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok((
                row.line,
                (
                    serde_json::from_value(row.approved)?,
                    serde_json::from_value(row.basis)?,
                ),
            ))
        })
        .collect()
}

/// The lines of the items of `exam`'s version, by item.
async fn lines(
    connection: &mut PgConnection,
    exam: &Exam,
) -> Result<HashMap<i64, i64>, sqlx::Error> {
    let ids: Vec<i64> = (exam.sections.iter())
        .flat_map(|section| section.items.iter().map(|each| each.id))
        .collect();
    let rows = sqlx::query!(
        r#"SELECT id, COALESCE(lineage, id) AS "line!" FROM exam_items WHERE id = ANY($1)"#,
        &ids
    )
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.line)).collect())
}

/// The approved explanations of the items of version `which` of exam `id`;
/// `None` when there is no such exam.
async fn read(
    connection: &mut PgConnection,
    id: i64,
) -> Result<Option<Vec<ItemExplanation>>, db::Error> {
    let Some(exam) = load_exam(connection, id, Which::Current).await? else {
        return Ok(None);
    };
    let language = shown_language(exam.level, feedback_language(connection).await?);
    let approved = approved_lines(connection, id).await?;
    let lines = lines(connection, &exam).await?;
    let mut found = Vec::new();
    for section in &exam.sections {
        for each in &section.items {
            let Some((texts, seen)) = lines.get(&each.id).and_then(|line| approved.get(line))
            else {
                continue;
            };
            let now = basis(exam.level, section.skill, &section.stimulus, &each.item);
            found.push(ItemExplanation {
                item_id: each.id,
                language,
                text: texts.get(language).to_owned(),
                texts: texts.clone(),
                stale: now.as_ref() != Some(seen),
            });
        }
    }
    Ok(Some(found))
}

/// The approved explanations of the items of an exam's current version
/// (the draft when there is one), as its preview shows them.
#[utoipa::path(
    get,
    path = "/api/exams/{id}/explanations",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = OK, description = "The approved explanations, in exam order", body = Vec<ItemExplanation>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
    ),
)]
async fn exam_explanations(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<ItemExplanation>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let error = |error: db::Error| internal_error("read an exam's explanations", &*error);
    let mut connection = state
        .pool
        .acquire()
        .await
        .map_err(db::Error::from)
        .map_err(error)?;
    read(&mut connection, id)
        .await
        .map_err(error)?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}
