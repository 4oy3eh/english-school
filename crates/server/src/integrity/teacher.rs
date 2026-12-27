//! `GET /api/assignments/{id}/students/{student_id}/behaviour`: the flags
//! of a student's attempt and what their runner page recorded, for the
//! teacher.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error,
    read::{Kinds, RecordedEvent, Scope, answer_lengths, events_of},
    reviews::{ClaudeFlag, current_flags},
    rules::{Flag, evaluate},
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db, login,
    results::work::attempt_of,
};

/// The teacher's route of behaviour.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get_behaviour))
}

/// How a student behaved during their attempt.
#[derive(Serialize, ToSchema)]
pub struct Behaviour {
    /// What the rules found, strongest first; empty when nothing.
    flags: Vec<Flag>,
    /// The current flags of Claude Code's integrity review, strongest
    /// first; empty when none.
    claude_flags: Vec<ClaudeFlag>,
    /// What the runner page recorded, page load by page load in the order
    /// they came, each in the page's order.
    events: Vec<RecordedEvent>,
}

/// The flags of the student's attempt at the test, with the events they
/// rest on among everything the runner page recorded. Advisory: a flag
/// never changes a score.
#[utoipa::path(
    get,
    path = "/api/assignments/{id}/students/{student_id}/behaviour",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "Student id"),
    ),
    responses(
        (status = OK, description = "The flags and the events", body = Behaviour),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "The student has not started the test"),
    ),
)]
async fn get_behaviour(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id)): Path<(i64, i64)>,
) -> Result<Json<Behaviour>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let read = async {
        let mut connection = state.pool.acquire().await?;
        let Some(attempt) = attempt_of(&mut connection, id, student_id).await? else {
            return Ok(None);
        };
        let scope = Scope::Attempt(attempt);
        let events = (events_of(&mut connection, scope, Kinds::All).await?)
            .remove(&attempt)
            .unwrap_or_default();
        let lengths = (answer_lengths(&mut connection, scope).await?)
            .remove(&attempt)
            .unwrap_or_else(HashMap::new);
        let flags = evaluate(&events, &lengths);
        let claude_flags = (current_flags(&mut connection, Some(attempt), None).await?)
            .remove(&attempt)
            .unwrap_or_default();
        Ok(Some(Behaviour {
            flags,
            claude_flags,
            events,
        }))
    };
    read.await
        .map_err(|error: db::Error| internal_error("read behaviour", &*error))?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}
