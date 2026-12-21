//! Teacher routes that read: the exams, one exam with its answer key (the
//! preview), and the exam's pictures and recordings.

use axum::{
    Json,
    extract::{Path, Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sqlx::PgConnection;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    content::{Level, Skill, Status, from_text},
    exam::{Exam, Which, load_exam, stored_minutes},
    internal_error,
    papers::{PaperMinutes, papers_of, with_minutes},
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
        .routes(routes!(get_asset))
}

/// An exam in the list.
#[derive(Serialize, ToSchema)]
struct ExamSummary {
    /// Exam id.
    id: i64,
    /// Title of the current version.
    title: String,
    /// Cambridge level.
    level: Level,
    /// Published when one of its versions is, else a draft.
    status: Status,
    /// The year of the paper, when known.
    year: Option<i16>,
    /// The papers with their minutes, in Cambridge order.
    papers: Vec<PaperMinutes>,
    /// Number of sections of the current version.
    sections: i64,
    /// Whether a student answered any of its items; such an exam is never
    /// deleted.
    answered: bool,
}

/// Every exam of the school, newest first, as its current version: the
/// draft when there is one.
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
    let failed = |error: &dyn std::fmt::Display| internal_error("list exams", error);
    let mut connection = state.pool.acquire().await.map_err(|error| failed(&error))?;
    let rows = current_versions(&mut connection)
        .await
        .map_err(|error| failed(&error))?;
    let mut stored = stored_minutes(&mut connection, None)
        .await
        .map_err(|error| failed(&*error))?;
    rows.into_iter()
        .map(|row| {
            let level = from_text(&row.level)?;
            let skills = (row.skills.unwrap_or_default().iter())
                .map(|skill| from_text::<Skill>(skill))
                .collect::<Result<Vec<_>, _>>()?;
            let papers = papers_of(level, skills.iter().copied());
            Ok(ExamSummary {
                id: row.id,
                title: row.title,
                level,
                status: if row.published {
                    Status::Published
                } else {
                    Status::Draft
                },
                year: row.year,
                papers: with_minutes(level, &papers, &stored.remove(&row.id).unwrap_or_default()),
                sections: i64::try_from(skills.len()).unwrap_or(i64::MAX),
                answered: row.answered,
            })
        })
        .collect::<Result<_, serde_json::Error>>()
        .map(Json)
        .map_err(|error| failed(&error))
}

/// The current version of an exam in the list: its exam, title, level,
/// year, sections' skills, and whether any version is published or
/// answered.
struct CurrentVersion {
    id: i64,
    title: String,
    level: String,
    year: Option<i16>,
    published: bool,
    skills: Option<Vec<String>>,
    answered: bool,
}

/// The current version of every exam, newest exam first.
async fn current_versions(
    connection: &mut PgConnection,
) -> Result<Vec<CurrentVersion>, sqlx::Error> {
    sqlx::query_as!(
        CurrentVersion,
        r#"SELECT e.id, v.title, v.level, v.year,
                  EXISTS (SELECT 1 FROM exam_versions p
                          WHERE p.exam_id = e.id AND p.state = 'published') AS "published!",
                  (SELECT array_agg(skill ORDER BY position) FROM exam_sections
                   WHERE version_id = v.id) AS skills,
                  EXISTS (SELECT 1 FROM answer_events a
                          JOIN exam_items i ON i.id = a.exam_item_id
                          JOIN exam_sections s ON s.id = i.section_id
                          JOIN exam_versions w ON w.id = s.version_id
                          WHERE w.exam_id = e.id) AS "answered!"
           FROM exams e
           JOIN LATERAL (SELECT * FROM exam_versions WHERE exam_id = e.id
                         ORDER BY number DESC LIMIT 1) v ON true
           ORDER BY e.id DESC"#
    )
    .fetch_all(connection)
    .await
}

/// The current version of an exam, for the teacher's preview and the
/// editor: what students will see, plus the answers and what stops it from
/// being published.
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
    let failed = |error: &dyn std::fmt::Display| internal_error("get exam", error);
    let mut connection = state.pool.acquire().await.map_err(|error| failed(&error))?;
    load_exam(&mut connection, id, Which::Current)
        .await
        .map_err(|error| failed(&*error))?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// A picture or recording of an exam, for teachers, for the students of an
/// open lesson room on it and for students with an attempt at a test of
/// it. Range requests are answered, so the audio player can seek.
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
        (status = FORBIDDEN, description = "Neither a teacher, nor in a lesson on this exam, nor sitting a test of it"),
        (status = NOT_FOUND, description = "No such exam or asset"),
    ),
)]
async fn get_asset(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, name)): Path<(i64, String)>,
    request: Request,
) -> Result<Response, StatusCode> {
    // A teacher, a student in an open lesson room on this exam, or a
    // student with an attempt at a test of it.
    let user = auth.user().await.ok_or(StatusCode::UNAUTHORIZED)?;
    let allowed = user.role == Role::Teacher
        || state.lessons.student_sees_exam(user.id, id)
        || sits_exam(&state, user.id, id)
            .await
            .map_err(|error| internal_error("check an exam's student", &error))?;
    if !allowed {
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

/// Whether `student` has an attempt at a test of exam `id`.
async fn sits_exam(state: &AppState, student: i64, id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM exam_attempts t JOIN exam_versions v ON v.id = t.version_id
               WHERE t.student_id = $1 AND v.exam_id = $2
           ) AS "sits!""#,
        student,
        id
    )
    .fetch_one(&state.pool)
    .await
}
