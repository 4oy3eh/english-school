//! HTTP routes of lessons: open a room (a mock exam makes an on-site test,
//! or runs one planned in Tests), list the rooms a user may join, and the
//! exam of a room for its members.

use std::collections::BTreeSet;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error,
    messages::{AnswerMode, Control, LessonSummary, NewLesson, OpenedLesson, Pace},
    room::{Member, Room, RoomSetup},
    socket,
};
use crate::{
    AppState,
    assignments::{NewTest, create_on_site},
    auth::{AuthSession, Role, User},
    exams::{Exam, Which, content::from_text, load_exam, papers::Paper},
    login,
};

/// The lesson routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_lessons, open_lesson))
        .routes(routes!(lesson_exam))
        .routes(routes!(open_test_lesson))
        .routes(routes!(socket::connect))
}

/// The logged-in user, any role; `401` without a session.
pub(super) async fn any_user(auth: &AuthSession) -> Result<User, StatusCode> {
    auth.user().await.ok_or(StatusCode::UNAUTHORIZED)
}

/// Opens a room on a published exam for the chosen students; the teacher
/// then joins it over the WebSocket like everyone else. A mock exam
/// ("each alone") makes an on-site test of the chosen papers, waiting for
/// "Start now", which the students sit as attempts.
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
        (status = UNPROCESSABLE_ENTITY, description = "No such exam, no students, an id that is not a student, or for a mock exam papers the exam does not have or minutes out of 1–600"),
    ),
)]
async fn open_lesson(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(new): Json<NewLesson>,
) -> Result<(StatusCode, Json<OpenedLesson>), StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let mut exam = published_exam(&state, new.exam_id).await?;
    let students = members(&state, &new.student_ids).await?;
    let (assignment_id, pace) = match new.answer_mode {
        AnswerMode::Shared => (None, Pace::Student),
        AnswerMode::Individual => {
            let test = NewTest {
                teacher: teacher.id,
                title: &exam.title,
                exam_id: exam.id,
                papers: &new.papers,
                minutes: new.minutes,
                window: None,
                student_ids: &new.student_ids,
            };
            let id = create_on_site(&state.pool, test)
                .await
                .map_err(|error| internal_error("open lesson", &*error))?
                .ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
            exam.sections
                .retain(|section| new.papers.contains(&section.paper));
            (Some(id), new.pace)
        }
    };
    let room = state.lessons.open(RoomSetup {
        teacher: Member {
            id: teacher.id,
            username: teacher.username,
        },
        students,
        exam,
        control: new.control,
        answer_mode: new.answer_mode,
        assignment_id,
        pace,
        stopped: false,
    });
    tracing::info!(lesson = room.id, exam = room.exam.id, "lesson opened");
    Ok((StatusCode::CREATED, Json(OpenedLesson { id: room.id })))
}

/// The students `ids`, by username; `422` when there are none or an id is
/// not a student.
async fn members(state: &AppState, ids: &[i64]) -> Result<Vec<Member>, StatusCode> {
    let wanted: BTreeSet<i64> = ids.iter().copied().collect();
    let students = sqlx::query_as!(
        Member,
        "SELECT id, username FROM users
         WHERE role = 'student' AND id = ANY($1)
         ORDER BY lower(username)",
        ids
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("open lesson", &error))?;
    if wanted.is_empty() || students.len() != wanted.len() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    Ok(students)
}

/// Opens the room of an on-site test planned in Tests: a mock exam of its
/// papers for its students, student-paced, waiting for "Start now" unless
/// it started. Gives the room already open on it instead of a second one.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/lesson",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    responses(
        (status = CREATED, description = "The room is open", body = OpenedLesson),
        (status = OK, description = "A room was open on the test already", body = OpenedLesson),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such test"),
        (status = CONFLICT, description = "A test in a window, or its exam is not published"),
    ),
)]
async fn open_test_lesson(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<(StatusCode, Json<OpenedLesson>), StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    if let Some(room) = state.lessons.of_test(id) {
        return Ok((StatusCode::OK, Json(OpenedLesson { id: room.id })));
    }
    let failed = |error: &dyn std::fmt::Display| internal_error("open a test's lesson", error);
    let test = sqlx::query!(
        r#"SELECT kind, exam_id, papers, stopped_at IS NOT NULL AS "stopped!"
           FROM assignments WHERE id = $1"#,
        id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| failed(&error))?
    .ok_or(StatusCode::NOT_FOUND)?;
    if test.kind != "on_site" {
        return Err(StatusCode::CONFLICT);
    }
    let papers = (test.papers.iter())
        .map(|paper| from_text::<Paper>(paper))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| failed(&error))?;
    let mut exam = published_exam(&state, test.exam_id)
        .await
        .map_err(|status| match status {
            StatusCode::UNPROCESSABLE_ENTITY => StatusCode::CONFLICT,
            other => other,
        })?;
    exam.sections
        .retain(|section| papers.contains(&section.paper));
    let students = test_members(&state, id).await?;
    let room = state.lessons.open(RoomSetup {
        teacher: Member {
            id: teacher.id,
            username: teacher.username,
        },
        students,
        exam,
        control: Control::Teacher,
        answer_mode: AnswerMode::Individual,
        assignment_id: Some(id),
        pace: Pace::Student,
        stopped: test.stopped,
    });
    tracing::info!(lesson = room.id, assignment = id, "test lesson opened");
    Ok((StatusCode::CREATED, Json(OpenedLesson { id: room.id })))
}

/// The students of test `id`, by username.
async fn test_members(state: &AppState, id: i64) -> Result<Vec<Member>, StatusCode> {
    sqlx::query_as!(
        Member,
        "SELECT u.id, u.username FROM assignment_students s JOIN users u ON u.id = s.student_id
         WHERE s.assignment_id = $1 ORDER BY lower(u.username)",
        id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("open a test's lesson", &error))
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
        assignment_id: room.assignment_id,
    }
}

/// The exam a room runs, for its members, answer key included (answers are
/// revealed section by section by the room's check). A student of a mock
/// exam gets the items of the checked parts only: the others come empty.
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
    Ok(Json(room.exam_for(user.id)))
}
