//! `GET /api/assignments/{id}/students/{student_id}/events`: what a
//! student's runner page recorded, for the teacher.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{TAG, events::Kind, internal_error};
use crate::{
    AppState,
    attempts::time::rfc3339,
    auth::{AuthSession, Role},
    db,
    exams::content::from_text,
    login,
    results::work::attempt_of,
};

/// The teacher's route of events.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list_events))
}

/// An event the runner page recorded.
#[derive(Serialize, ToSchema)]
pub struct RecordedEvent {
    /// What happened.
    kind: Kind,
    /// The page load it happened on.
    page: String,
    /// Its number on the page.
    seq: i32,
    /// Milliseconds since the page opened, by the page's clock.
    page_ms: i64,
    /// The item, for an answer, a paste or an insert.
    item_id: Option<i64>,
    /// How many characters were pasted or inserted.
    chars: Option<i32>,
    /// The browser's input type of an insert.
    input_type: Option<String>,
    /// Whether a script made an insert.
    scripted: Option<bool>,
    /// A page load: the browser's id kept in its storage.
    device: Option<String>,
    /// A page load: the browser's User-Agent.
    user_agent: Option<String>,
    /// When the server got it, RFC 3339 in UTC.
    received_at: String,
}

/// What the student's runner page recorded during their attempt at the
/// test, page load by page load in the order they came, each in the
/// page's order. Empty when nothing came.
#[utoipa::path(
    get,
    path = "/api/assignments/{id}/students/{student_id}/events",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "Student id"),
    ),
    responses(
        (status = OK, description = "The events", body = [RecordedEvent]),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "The student has not started the test"),
    ),
)]
async fn list_events(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id)): Path<(i64, i64)>,
) -> Result<Json<Vec<RecordedEvent>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let read = async {
        let mut connection = state.pool.acquire().await?;
        match attempt_of(&mut connection, id, student_id).await? {
            Some(attempt) => Ok(Some(events_of(&mut connection, attempt).await?)),
            None => Ok(None),
        }
    };
    read.await
        .map_err(|error: db::Error| internal_error("read events", &*error))?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// The events of `attempt`: page loads in the order their first event
/// came, each in the page's order.
async fn events_of(
    connection: &mut sqlx::PgConnection,
    attempt: i64,
) -> Result<Vec<RecordedEvent>, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT kind, page, seq, page_ms, item_id, chars, input_type, scripted, device,
                  user_agent,
                  (extract(epoch FROM received_at) * 1000)::bigint AS "received_ms!"
           FROM integrity_events
           WHERE attempt_id = $1
           ORDER BY min(received_at) OVER (PARTITION BY page), page, page_ms, seq"#,
        attempt
    )
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(RecordedEvent {
                kind: from_text(&row.kind)?,
                page: row.page,
                seq: row.seq,
                page_ms: row.page_ms,
                item_id: row.item_id,
                chars: row.chars,
                input_type: row.input_type,
                scripted: row.scripted,
                device: row.device,
                user_agent: row.user_agent,
                received_at: rfc3339(row.received_ms),
            })
        })
        .collect()
}
