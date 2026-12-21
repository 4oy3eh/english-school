//! HTTP routes of lessons: open a room, list the rooms a user may join, and
//! the exam of a room for its members.

use std::collections::BTreeSet;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error,
    messages::{LessonSummary, NewLesson, OpenedLesson},
    room::{Member, Room},
    socket,
};
use crate::{
    AppState,
    auth::{AuthSession, Role, User},
    exams::{Exam, Which, load_exam},
    login,
};

/// The lesson routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_lessons, open_lesson))
        .routes(routes!(lesson_exam))
        .routes(routes!(socket::connect))
}

/// The logged-in user, any role; `401` without a session.
pub(super) async fn any_user(auth: &AuthSession) -> Result<User, StatusCode> {
    auth.user().await.ok_or(StatusCode::UNAUTHORIZED)
}

/// Opens a room on a published exam for the chosen students; the teacher
/// then joins it over the WebSocket like everyone else.
#[utoipa::path(
    post,
    path = "/api/lessons",
    tag = TAG,
    request_body = NewLesson,
    responses(
        (status = CREATED, description = "The room is open", body = OpenedLesson),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = CONFLICT, description = "Nothing of the exam is published"),
        (status = UNPROCESSABLE_ENTITY, description = "No such exam, no students, or an id that is not a student"),
    ),
)]
async fn open_lesson(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(new): Json<NewLesson>,
) -> Result<(StatusCode, Json<OpenedLesson>), StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let exam = published_exam(&state, new.exam_id).await?;
    let wanted: BTreeSet<i64> = new.student_ids.iter().copied().collect();
    let students = sqlx::query_as!(
        Member,
        "SELECT id, username FROM users
         WHERE role = 'student' AND id = ANY($1)
         ORDER BY lower(username)",
        &new.student_ids
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("open lesson", &error))?;
    if wanted.is_empty() || students.len() != wanted.len() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let teacher = Member {
        id: teacher.id,
        username: teacher.username,
    };
    let room = state
        .lessons
        .open(teacher, students, exam, new.control, new.answer_mode);
    tracing::info!(lesson = room.id, exam = room.exam.id, "lesson opened");
    Ok((StatusCode::CREATED, Json(OpenedLesson { id: room.id })))
}

/// The published version of exam `id`, which a room runs; `409` when the
/// exam has none, `422` when there is no such exam or it has no sections.
async fn published_exam(state: &AppState, id: i64) -> Result<Exam, StatusCode> {
    let failed = |error: &dyn std::fmt::Display| internal_error("open lesson", error);
    let mut connection = state.pool.acquire().await.map_err(|error| failed(&error))?;
    let published = load_exam(&mut connection, id, Which::Published)
        .await
        .map_err(|error| failed(&*error))?;
    if let Some(exam) = published {
        return Some(exam)
            .filter(|exam| !exam.sections.is_empty())
            .ok_or(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let exists = sqlx::query_scalar!(r#"SELECT 1 AS "one!" FROM exams WHERE id = $1"#, id)
        .fetch_optional(&mut *connection)
        .await
        .map_err(|error| failed(&error))?;
    Err(if exists.is_some() {
        StatusCode::CONFLICT
    } else {
        StatusCode::UNPROCESSABLE_ENTITY
    })
}

/// The open rooms the logged-in user may join: a teacher's own, a
/// student's where they were invited.
#[utoipa::path(
    get,
    path = "/api/lessons",
    tag = TAG,
    responses(
        (status = OK, description = "Open rooms, newest first", body = Vec<LessonSummary>),
        (status = UNAUTHORIZED, description = "No session"),
    ),
)]
async fn list_lessons(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<LessonSummary>>, StatusCode> {
    let user = any_user(&auth).await?;
    let rooms = state.lessons.joinable_by(user.id);
    Ok(Json(rooms.iter().map(|room| summary(room)).collect()))
}

fn summary(room: &Room) -> LessonSummary {
    LessonSummary {
        id: room.id,
        exam_id: room.exam.id,
        exam_title: room.exam.title.clone(),
        teacher: room.teacher.username.clone(),
        answer_mode: room.answer_mode,
    }
}

/// The exam a room runs, for its members, answer key included (answers are
/// revealed section by section by the room's check).
#[utoipa::path(
    get,
    path = "/api/lessons/{id}/exam",
    tag = TAG,
    params(("id" = i64, Path, description = "Lesson (room) id")),
    responses(
        (status = OK, description = "The exam", body = Exam),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a member of the room"),
        (status = NOT_FOUND, description = "No such open room"),
    ),
)]
async fn lesson_exam(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Exam>, StatusCode> {
    let user = any_user(&auth).await?;
    let room = state.lessons.get(id).ok_or(StatusCode::NOT_FOUND)?;
    if !room.may_join(user.id) {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(Json(room.exam.clone()))
}
