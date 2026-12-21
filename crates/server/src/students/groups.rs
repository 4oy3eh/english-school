//! Groups of students: a name, the Cambridge level the group studies for
//! and its students. A group belongs to the school: every teacher sees and
//! changes every group. Deleting a group keeps its students.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{Created, TAG, internal_error};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db,
    exams::content::{Level, from_text, to_text},
    login,
};

/// The group routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_groups, create_group))
        .routes(routes!(update_group, delete_group))
}

/// A group of students.
#[derive(Serialize, ToSchema)]
struct Group {
    /// Group id.
    id: i64,
    /// Name, unique regardless of case.
    name: String,
    /// The Cambridge level the group studies for.
    level: Level,
    /// Its students.
    student_ids: Vec<i64>,
}

/// Every group, by name.
#[utoipa::path(
    get,
    path = "/api/groups",
    tag = TAG,
    responses(
        (status = OK, description = "All groups", body = Vec<Group>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn list_groups(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<Group>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let rows = sqlx::query!(
        r#"SELECT g.id, g.name, g.level,
               coalesce(array_agg(m.student_id ORDER BY m.student_id)
                   FILTER (WHERE m.student_id IS NOT NULL), '{}') AS "student_ids!"
           FROM groups g
           LEFT JOIN group_members m ON m.group_id = g.id
           GROUP BY g.id
           ORDER BY lower(g.name)"#
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("list groups", &error))?;
    rows.into_iter()
        .map(|row| {
            Ok(Group {
                id: row.id,
                name: row.name,
                level: from_text(&row.level)?,
                student_ids: row.student_ids,
            })
        })
        .collect::<Result<_, serde_json::Error>>()
        .map(Json)
        .map_err(|error| internal_error("read a group's level", &error))
}

/// A group as the teacher saves it: every field at once.
#[derive(Deserialize, ToSchema)]
struct GroupInput {
    /// Name, unique regardless of case; not empty.
    name: String,
    /// A Cambridge level; not the reasoning test (`IQ`).
    level: Level,
    /// Its students; every id must be a student.
    student_ids: Vec<i64>,
}

/// What saving a group came to.
enum Saved {
    /// Saved; the group's id.
    Group(i64),
    /// No group has the id.
    NotFound,
    /// An id of the students is not a student.
    NotStudents,
    /// Another group has the name.
    NameTaken,
}

/// Creates a group with its students.
#[utoipa::path(
    post,
    path = "/api/groups",
    tag = TAG,
    request_body = GroupInput,
    responses(
        (status = CREATED, description = "The group is created", body = Created),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = CONFLICT, description = "Another group has this name"),
        (status = UNPROCESSABLE_ENTITY, description = "Empty name, the IQ level, or an id that is not a student"),
    ),
)]
async fn create_group(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(group): Json<GroupInput>,
) -> Result<(StatusCode, Json<Created>), StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let id = answer(save_group(&state.pool, None, &group).await)?;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

/// Changes a group's name, level and students.
#[utoipa::path(
    put,
    path = "/api/groups/{id}",
    tag = TAG,
    params(("id" = i64, Path, description = "Group id")),
    request_body = GroupInput,
    responses(
        (status = NO_CONTENT, description = "The group is saved"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such group"),
        (status = CONFLICT, description = "Another group has this name"),
        (status = UNPROCESSABLE_ENTITY, description = "Empty name, the IQ level, or an id that is not a student"),
    ),
)]
async fn update_group(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(group): Json<GroupInput>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    answer(save_group(&state.pool, Some(id), &group).await)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes a group; its students keep their accounts.
#[utoipa::path(
    delete,
    path = "/api/groups/{id}",
    tag = TAG,
    params(("id" = i64, Path, description = "Group id")),
    responses(
        (status = NO_CONTENT, description = "The group is deleted"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such group"),
    ),
)]
async fn delete_group(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let deleted = sqlx::query!("DELETE FROM groups WHERE id = $1", id)
        .execute(&state.pool)
        .await
        .map_err(|error| internal_error("delete a group", &error))?
        .rows_affected();
    if deleted == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The status of a save that did not succeed, or the group's id.
fn answer(saved: Result<Option<Saved>, db::Error>) -> Result<i64, StatusCode> {
    match saved {
        Ok(Some(Saved::Group(id))) => Ok(id),
        Ok(Some(Saved::NotFound)) => Err(StatusCode::NOT_FOUND),
        Ok(Some(Saved::NameTaken)) => Err(StatusCode::CONFLICT),
        Ok(Some(Saved::NotStudents) | None) => Err(StatusCode::UNPROCESSABLE_ENTITY),
        Err(error) => Err(internal_error("save a group", &error)),
    }
}

/// Creates the group (`id` is `None`) or changes it, with its students, in
/// one transaction; `None` (nothing written) for an empty name or the IQ
/// level.
async fn save_group(
    pool: &PgPool,
    id: Option<i64>,
    group: &GroupInput,
) -> Result<Option<Saved>, db::Error> {
    let name = group.name.trim();
    if name.is_empty() || group.level == Level::Iq {
        return Ok(None);
    }
    let level = to_text(&group.level)?;
    let mut transaction = pool.begin().await?;
    let saved = match id {
        None => sqlx::query_scalar!(
            "INSERT INTO groups (name, level) VALUES ($1, $2) RETURNING id",
            name,
            level
        )
        .fetch_one(&mut *transaction)
        .await
        .map(Some),
        Some(id) => {
            sqlx::query_scalar!(
                "UPDATE groups SET name = $2, level = $3 WHERE id = $1 RETURNING id",
                id,
                name,
                level
            )
            .fetch_optional(&mut *transaction)
            .await
        }
    };
    let id = match saved {
        Ok(Some(id)) => id,
        Ok(None) => return Ok(Some(Saved::NotFound)),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Ok(Some(Saved::NameTaken));
        }
        Err(error) => return Err(error.into()),
    };
    if !set_members(&mut transaction, id, &group.student_ids).await? {
        // Dropping the transaction rolls the group back.
        return Ok(Some(Saved::NotStudents));
    }
    transaction.commit().await?;
    Ok(Some(Saved::Group(id)))
}

/// Makes `student_ids` the group's students; `false` when an id is not a
/// student.
async fn set_members(
    transaction: &mut Transaction<'_, Postgres>,
    group_id: i64,
    student_ids: &[i64],
) -> Result<bool, db::Error> {
    let mut unique_ids = student_ids.to_vec();
    unique_ids.sort_unstable();
    unique_ids.dedup();
    sqlx::query!("DELETE FROM group_members WHERE group_id = $1", group_id)
        .execute(&mut **transaction)
        .await?;
    let added = sqlx::query!(
        "INSERT INTO group_members (group_id, student_id)
         SELECT $1, id FROM users WHERE id = ANY($2) AND role = 'student'",
        group_id,
        &unique_ids
    )
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    Ok(usize::try_from(added).ok() == Some(unique_ids.len()))
}
