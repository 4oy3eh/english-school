//! Lesson rooms: a teacher opens a room on a published exam for some
//! students; everyone joins over a WebSocket and sees the same section, the
//! same recording position and, after a check, the answers. Discussion
//! lessons have no timer (domain rule 2).
//!
//! - [`messages`]: the WebSocket messages and the HTTP bodies.
//! - [`room`]: the rooms in memory and what each message may do.
//! - `progress`: where each student of a mock exam stands, for the
//!   teacher.
//! - `routes` and `socket`: the `/api/lessons` routes and the WebSocket.

pub mod messages;
pub(crate) mod progress;
pub mod room;
mod routes;
mod socket;

use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;

pub use room::Rooms;

use crate::AppState;

/// Tag of the lesson operations in the OpenAPI document.
const TAG: &str = "lessons";

/// The lesson routes with their OpenAPI operations; they need the login
/// layer around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    routes::routes()
}

/// Logs a failed call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "lessons: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
