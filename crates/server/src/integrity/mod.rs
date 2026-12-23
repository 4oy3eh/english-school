//! Integrity (step 3.4): what a student's runner page records during an
//! exam, kept append-only and apart from grading, so a flag never changes
//! a score. `docs/DECISIONS.md`, "Integrity".
//!
//! - [`events`]: the events a page sends and the checks of a batch, tested
//!   in `events_tests.rs`;
//! - `ingest`: the student's route that keeps them, once each;
//! - `teacher`: the teacher's route that lists them.

pub mod events;
mod ingest;
mod teacher;

#[cfg(test)]
#[path = "events_tests.rs"]
mod events_tests;

use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;

use crate::AppState;

/// Tag of the integrity operations in the OpenAPI document.
const TAG: &str = "integrity";

/// The routes of integrity events with their OpenAPI operations; they need
/// the login layer around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    ingest::routes().merge(teacher::routes())
}

/// Logs a failed call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "integrity: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
