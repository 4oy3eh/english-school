//! Explanations of items, first experiment (step 4.3). The teacher asks
//! for drafts on random published items; an `item.explain` job writes why
//! the key is right in English, Ukrainian and Russian; the teacher marks
//! each draft satisfied or not, corrects it, and only an approved text is
//! shown, in the exam's preview (domain rule 1). No student gets one yet:
//! later only in homework, never in an exam. `docs/DECISIONS.md`,
//! "Explanations".
//!
//! - [`prompt`]: which items the AI can explain, what it is shown, the
//!   prompt and the check of a result;
//! - `drafts`: the random drafts, the queue the teacher reviews and the
//!   teacher's mark;
//! - [`stats`]: the satisfied share and the word counts, as pure functions;
//! - `approved`: the approved texts of an exam's items, for its preview;
//! - [`proposed`]: drafts Claude Code writes through MCP
//!   (`propose_explanation`), stored as done jobs and withdrawn while
//!   unmarked.

mod approved;
mod drafts;
pub mod prompt;
pub mod proposed;
pub mod stats;

#[cfg(test)]
#[path = "prompt_tests.rs"]
mod prompt_tests;
#[cfg(test)]
#[path = "stats_tests.rs"]
mod stats_tests;

use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;

pub use drafts::check_result;

use crate::AppState;

/// Tag of the explanation operations in the OpenAPI document.
const TAG: &str = "explanations";

/// The teacher's routes of the explanations with their OpenAPI operations;
/// they need the login layer around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    drafts::routes().merge(approved::routes())
}

/// Logs a failed call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "explanations: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
