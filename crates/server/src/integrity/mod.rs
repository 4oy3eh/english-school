//! Integrity (step 3.4): what a student's runner page records during an
//! exam, kept append-only and apart from grading, and the rules that turn
//! it into flags for the teacher. A flag never changes a score.
//! `docs/DECISIONS.md`, "Integrity".
//!
//! - [`events`]: the events a page sends and the checks of a batch, tested
//!   in `events_tests.rs`;
//! - `ingest`: the student's route that keeps them, once each;
//! - [`read`]: reading them back, and the strongest flag of each attempt
//!   of a test;
//! - [`rules`] with `presence`: the flags, tested in `rules_tests.rs`;
//! - [`reviews`]: Claude Code's reviews and their flags (step 4a of
//!   `docs/MCP.md`), written through MCP, read for the teacher;
//! - `teacher`: the teacher's route of the flags and the events;
//! - [`timeline`]: the numbers of the behaviour timeline (step 4b of
//!   `docs/MCP.md`): leaves, parts, returns, pace, a window, the parts
//!   finished; tested in `timeline/tests.rs`.

pub mod events;
mod ingest;
mod presence;
pub mod read;
pub mod reviews;
pub mod rules;
mod teacher;
pub mod timeline;

#[cfg(test)]
#[path = "events_tests.rs"]
mod events_tests;

#[cfg(test)]
#[path = "rules_tests.rs"]
mod rules_tests;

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
