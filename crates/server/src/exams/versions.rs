//! Versions of an exam: a draft made from the current version to be
//! edited, throwing it away, publishing it, and a copy of an exam as a new
//! one.
//!
//! A version once published is never changed. Publishing a draft retires
//! the published version, which stays for the answers that point to its
//! items; publishing an exam without a draft puts its newest retired
//! version back.

use std::collections::BTreeSet;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    exam::{Exam, Problem, Which, load_exam},
    import::{Copy, copy_assets, remove_copies},
    internal_error,
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db, login,
};

/// The version routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(start_draft, discard_draft))
        .routes(routes!(publish_exam))
        .routes(routes!(copy_exam))
}

/// What a request made: the new exam, section or item.
#[derive(Serialize, ToSchema)]
pub struct Created {
    /// Its id.
    pub id: i64,
}

/// The draft of an exam, to be edited: the one it has, else a new one
/// copied from its current version (new section and item ids, so the
/// answers to the published version keep pointing to it).
#[utoipa::path(
    post,
    path = "/api/exams/{id}/draft",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = OK, description = "The draft", body = Exam),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
    ),
)]
async fn start_draft(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Exam>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let failed = |error: &dyn std::fmt::Display| internal_error("start a draft", error);
    let mut transaction = state.pool.begin().await.map_err(|error| failed(&error))?;
    let versions = lock_versions(&mut transaction, id).await?;
    let Some(current) = versions.first() else {
        return Err(StatusCode::NOT_FOUND);
    };
    if current.state != "draft" {
        copy_version(&mut transaction, current.id, id, current.number + 1, None)
            .await
            .map_err(|error| failed(&error))?;
        tracing::info!(exam = id, teacher = teacher.id, "exam draft started");
    }
    let exam = load_exam(&mut transaction, id, Which::Current)
        .await
        .map_err(|error| failed(&*error))?
        .ok_or(StatusCode::NOT_FOUND)?;
    transaction.commit().await.map_err(|error| failed(&error))?;
    Ok(Json(exam))
}

/// Throws the draft away: the exam goes back to its newest other version,
/// as it was before the draft was started. Refused when the draft is the
/// exam's only version (an imported exam): the teacher deletes the exam
/// instead.
#[utoipa::path(
    delete,
    path = "/api/exams/{id}/draft",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = NO_CONTENT, description = "The draft is gone"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
        (status = CONFLICT, description = "No draft, or the draft is the only version"),
    ),
)]
async fn discard_draft(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let failed = |error: sqlx::Error| internal_error("discard a draft", &error);
    let mut transaction = state.pool.begin().await.map_err(failed)?;
    let versions = lock_versions(&mut transaction, id).await?;
    let draft = match versions.as_slice() {
        [newest, _, ..] if newest.state == "draft" => newest,
        _ => return Err(StatusCode::CONFLICT),
    };
    // Its sections and items go with it (ON DELETE CASCADE); nobody
    // answered them, since lessons run only the published version.
    sqlx::query!("DELETE FROM exam_versions WHERE id = $1", draft.id)
        .execute(&mut *transaction)
        .await
        .map_err(failed)?;
    transaction.commit().await.map_err(failed)?;
    tracing::info!(
        exam = id,
        version = draft.number,
        teacher = teacher.id,
        "exam draft discarded"
    );
    Ok(StatusCode::NO_CONTENT)
}

/// A version of an exam: id, number and state.
struct VersionRow {
    id: i64,
    number: i32,
    state: String,
}

/// The versions of exam `id`, newest first, with the exam row locked so
/// that drafts are started and published one at a time; `404` when the
/// exam does not exist.
async fn lock_versions(
    connection: &mut PgConnection,
    id: i64,
) -> Result<Vec<VersionRow>, StatusCode> {
    versions_of(connection, id)
        .await
        .map_err(|error| internal_error("lock exam versions", &error))?
        .ok_or(StatusCode::NOT_FOUND)
}

/// [`lock_versions`] for a caller with its own errors: `None` when the
/// exam does not exist.
async fn versions_of(
    connection: &mut PgConnection,
    id: i64,
) -> Result<Option<Vec<VersionRow>>, sqlx::Error> {
    let exam = sqlx::query_scalar!("SELECT id FROM exams WHERE id = $1 FOR UPDATE", id)
        .fetch_optional(&mut *connection)
        .await?;
    if exam.is_none() {
        return Ok(None);
    }
    sqlx::query_as!(
        VersionRow,
        "SELECT id, number, state FROM exam_versions WHERE exam_id = $1 ORDER BY number DESC",
        id
    )
    .fetch_all(connection)
    .await
    .map(Some)
}

/// The draft of exam `exam` for a change made outside the editor ("Add
/// this answer to the key"): the one it has, else a new one copied from
/// its current version, and whether it is that new one. The exam and the
/// draft stay locked, so edits and publishing wait. `None` when the exam
/// does not exist.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn locked_draft(
    connection: &mut PgConnection,
    exam: i64,
) -> Result<Option<(i64, bool)>, sqlx::Error> {
    let Some(versions) = versions_of(connection, exam).await? else {
        return Ok(None);
    };
    let Some(current) = versions.first() else {
        return Ok(None);
    };
    let fresh = current.state != "draft";
    let draft = if fresh {
        copy_version(connection, current.id, exam, current.number + 1, None).await?
    } else {
        current.id
    };
    sqlx::query_scalar!(
        "SELECT id FROM exam_versions WHERE id = $1 FOR UPDATE",
        draft
    )
    .fetch_one(connection)
    .await?;
    Ok(Some((draft, fresh)))
}

/// Publishes `draft` of exam `exam` for `teacher`, as "Publish" does: the
/// published version is retired. Its problems, and nothing changes, when
/// it has any. The caller holds the exam's row ([`locked_draft`]).
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn publish_draft(
    connection: &mut PgConnection,
    exam: i64,
    draft: i64,
    teacher: i64,
) -> Result<Result<(), Vec<Problem>>, db::Error> {
    let problems = draft_problems(connection, exam).await?;
    if !problems.is_empty() {
        return Ok(Err(problems));
    }
    put_live(connection, exam, draft, teacher).await?;
    Ok(Ok(()))
}

/// What stops exam `exam`'s current version from being published.
async fn draft_problems(
    connection: &mut PgConnection,
    exam: i64,
) -> Result<Vec<Problem>, db::Error> {
    Ok(load_exam(connection, exam, Which::Current)
        .await?
        .into_iter()
        .flat_map(|exam| exam.problems)
        .collect())
}

/// Makes `version` the published version of exam `exam`, retiring the one
/// published before.
async fn put_live(
    connection: &mut PgConnection,
    exam: i64,
    version: i64,
    teacher: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE exam_versions SET state = 'retired' WHERE exam_id = $1 AND state = 'published'",
        exam
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "UPDATE exam_versions SET state = 'published', published_by = $2, published_at = now()
         WHERE id = $1",
        version,
        teacher
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Copies version `from` with its sections and items into a draft of exam
/// `exam` numbered `number`, under `title` when given; returns its id.
async fn copy_version(
    connection: &mut PgConnection,
    from: i64,
    exam: i64,
    number: i32,
    title: Option<&str>,
) -> Result<i64, sqlx::Error> {
    let version = sqlx::query_scalar!(
        "INSERT INTO exam_versions (exam_id, number, title, level, year)
         SELECT $2, $3, coalesce($4::text, title), level, year FROM exam_versions WHERE id = $1
         RETURNING id",
        from,
        exam,
        number,
        title
    )
    .fetch_one(&mut *connection)
    .await?;
    let sections = sqlx::query_scalar!("SELECT id FROM exam_sections WHERE version_id = $1", from)
        .fetch_all(&mut *connection)
        .await?;
    for section in sections {
        let copy = sqlx::query_scalar!(
            "INSERT INTO exam_sections (version_id, position, title, skill, reported_skill, stimulus)
             SELECT $2, position, title, skill, reported_skill, stimulus
             FROM exam_sections WHERE id = $1
             RETURNING id",
            section,
            version
        )
        .fetch_one(&mut *connection)
        .await?;
        sqlx::query!(
            "INSERT INTO exam_items (section_id, position, content, lineage)
             SELECT $2, position, content, COALESCE(lineage, id)
             FROM exam_items WHERE section_id = $1",
            section,
            copy
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(version)
}

/// Publishes the draft after the teacher's preview: students get it from
/// now on, and the version they got before is retired. An exam without a
/// draft and with nothing published gets its newest version back.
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
        (status = CONFLICT, description = "Published already, with no draft"),
        (status = UNPROCESSABLE_ENTITY, description = "The draft has problems to fix", body = Vec<Problem>),
    ),
)]
async fn publish_exam(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, Response> {
    let teacher = login::require(&auth, Role::Teacher)
        .await
        .map_err(IntoResponse::into_response)?;
    let failed =
        |error: &dyn std::fmt::Display| internal_error("publish exam", error).into_response();
    let mut transaction = state.pool.begin().await.map_err(|error| failed(&error))?;
    let versions =
        (lock_versions(&mut transaction, id).await).map_err(IntoResponse::into_response)?;
    let newest = versions
        .first()
        .ok_or_else(|| StatusCode::NOT_FOUND.into_response())?;
    if newest.state == "draft" {
        let problems =
            (draft_problems(&mut transaction, id).await).map_err(|error| failed(&*error))?;
        if !problems.is_empty() {
            return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(problems)).into_response());
        }
    } else if versions.iter().any(|version| version.state == "published") {
        return Err(StatusCode::CONFLICT.into_response());
    }
    (put_live(&mut transaction, id, newest.id, teacher.id).await)
        .map_err(|error| failed(&error))?;
    transaction.commit().await.map_err(|error| failed(&error))?;
    tracing::info!(
        exam = id,
        version = newest.number,
        teacher = teacher.id,
        "exam published"
    );
    Ok(StatusCode::NO_CONTENT)
}

/// Copies an exam as a new one: a draft of its current version, with its
/// minutes and its own copies of the files. Its id is the old one with
/// `-copy` (then `-copy-2`, ...), its title ends with "(copy)".
#[utoipa::path(
    post,
    path = "/api/exams/{id}/copy",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = CREATED, description = "The copy", body = Created),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
    ),
)]
async fn copy_exam(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<(StatusCode, Json<Created>), StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let failed = |error: &dyn std::fmt::Display| internal_error("copy exam", error);
    let mut transaction = state.pool.begin().await.map_err(|error| failed(&error))?;
    let copy = insert_copy(&mut transaction, id)
        .await
        .map_err(|error| failed(&error))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let files = copy_files(&mut transaction, id, copy, &state.assets_dir)
        .await
        .map_err(|error| failed(&error))?;
    copy_assets(&files).await.map_err(|error| failed(&error))?;
    if let Err(error) = transaction.commit().await {
        remove_copies(&files).await;
        return Err(failed(&error));
    }
    tracing::info!(exam = id, copy, teacher = teacher.id, "exam copied");
    Ok((StatusCode::CREATED, Json(Created { id: copy })))
}

/// Inserts the copy of exam `id` with a draft of its current version and
/// its minutes; returns the new exam's id, `None` when `id` does not exist.
/// The exam's row stays locked, so two copies made at once take different
/// ids.
async fn insert_copy(connection: &mut PgConnection, id: i64) -> Result<Option<i64>, sqlx::Error> {
    let Some(current) = sqlx::query!(
        "SELECT e.source_id, v.id, v.title FROM exams e
         JOIN exam_versions v ON v.exam_id = e.id
         WHERE e.id = $1 ORDER BY v.number DESC LIMIT 1
         FOR UPDATE OF e",
        id
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(None);
    };
    let taken = sqlx::query_scalar!(
        "SELECT source_id FROM exams WHERE starts_with(source_id, $1)",
        current.source_id
    )
    .fetch_all(&mut *connection)
    .await?;
    let source_id = copy_source_id(&current.source_id, &taken.into_iter().collect());
    let copy = sqlx::query_scalar!(
        "INSERT INTO exams (source_id) VALUES ($1) RETURNING id",
        source_id
    )
    .fetch_one(&mut *connection)
    .await?;
    let title = format!("{} (copy)", current.title);
    copy_version(connection, current.id, copy, 1, Some(&title)).await?;
    sqlx::query!(
        "INSERT INTO exam_papers (exam_id, paper, minutes)
         SELECT $2, paper, minutes FROM exam_papers WHERE exam_id = $1",
        id,
        copy
    )
    .execute(&mut *connection)
    .await?;
    Ok(Some(copy))
}

/// Inserts a row for each file of exam `from` into exam `to`; returns the
/// copies of the files to make.
async fn copy_files(
    connection: &mut PgConnection,
    from: i64,
    to: i64,
    assets_dir: &std::path::Path,
) -> Result<Vec<Copy>, sqlx::Error> {
    let assets = sqlx::query!(
        "SELECT id, name, extension FROM exam_assets WHERE exam_id = $1",
        from
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut copies = Vec::with_capacity(assets.len());
    for asset in assets {
        let copy = sqlx::query_scalar!(
            "INSERT INTO exam_assets (exam_id, name, extension) VALUES ($1, $2, $3) RETURNING id",
            to,
            asset.name,
            asset.extension
        )
        .fetch_one(&mut *connection)
        .await?;
        copies.push(Copy {
            from: assets_dir.join(format!("{}.{}", asset.id, asset.extension)),
            to: assets_dir.join(format!("{copy}.{}", asset.extension)),
        });
    }
    Ok(copies)
}

/// The source id of a copy of `source`: `<source>-copy`, else
/// `<source>-copy-2`, `-copy-3`, ... the first one not `taken`.
fn copy_source_id(source: &str, taken: &BTreeSet<String>) -> String {
    let first = format!("{source}-copy");
    if !taken.contains(&first) {
        return first;
    }
    // Among `taken.len() + 1` numbers one is free.
    (2..=taken.len() + 2)
        .map(|number| format!("{first}-{number}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::copy_source_id;
    use std::collections::BTreeSet;

    #[test]
    fn a_copy_takes_the_first_free_id() {
        let taken = |ids: &[&str]| {
            ids.iter()
                .map(|id| (*id).to_owned())
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(copy_source_id("b1", &taken(&["b1"])), "b1-copy");
        assert_eq!(
            copy_source_id("b1", &taken(&["b1", "b1-copy", "b1-copy-2"])),
            "b1-copy-3"
        );
    }
}
