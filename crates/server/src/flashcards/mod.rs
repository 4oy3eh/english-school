//! Flashcards scheduled by FSRS: teachers make decks (one per topic) and give
//! them to students; students review the cards that are due, typing the
//! answer, and every answer is recorded as an event.
//!
//! - [`grade`]: the FSRS grade from correctness and response time.
//! - [`schedule`]: the next memory state and interval.
//! - [`config`]: the factors of both, from the environment.
//! - `student` and `teacher`: the `/api` routes of each role; `deck_cards`:
//!   the teacher's routes of one deck's cards.

pub mod config;
mod deck_cards;
pub mod grade;
pub mod schedule;
mod student;
mod teacher;

use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;

pub use config::Config;
pub use grade::Grade;
pub use schedule::Scheduler;

use crate::AppState;

/// Tag of the flashcard operations in the OpenAPI document.
const TAG: &str = "flashcards";

/// The flashcard routes of both roles with their OpenAPI operations; they
/// need the login layer around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .merge(student::routes())
        .merge(teacher::routes())
        .merge(deck_cards::routes())
}

/// Logs a failed database call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "flashcards: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
