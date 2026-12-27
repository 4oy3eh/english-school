//! A student's attempt at a test (step 3.2): its time, its answers and the
//! exam it is sat on without keys. `docs/DECISIONS.md`, "Exam runner".
//!
//! - [`time`]: the pure rules of the timer, tested in `time_tests.rs`;
//! - [`ledger`]: the time read from and written to the database;
//! - [`listening`]: the pure rules of the listening tracks, tested in
//!   `listening_tests.rs`;
//! - [`splice`]: an answer against the one before it as one splice in
//!   code points, tested in `splice_tests.rs`;
//! - `tracks`: the tracks' progress read from and written to the database;
//! - `view`: the exam as the student gets it, without keys;
//! - `answers`: an answer stored with its revision log;
//! - `student`: reading the attempt, saving answers, the part on screen,
//!   submit and "Start" again;
//! - `teacher`: "Give time";
//! - [`reset`]: a new empty attempt, the old one kept and marked replaced.

mod answers;
pub mod ledger;
pub mod listening;
pub mod reset;
pub mod splice;
mod stop;
mod student;
pub mod teacher;
pub mod time;
mod tracks;
mod view;

pub use stop::stop_in;
pub use tracks::{TrackView, track_views};

#[cfg(test)]
#[path = "time_tests.rs"]
mod time_tests;

#[cfg(test)]
#[path = "listening_tests.rs"]
mod listening_tests;

#[cfg(test)]
#[path = "splice_tests.rs"]
mod splice_tests;

use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;

use crate::AppState;

/// Tag of the attempt operations in the OpenAPI document.
const TAG: &str = "attempts";

/// The routes of attempts with their OpenAPI operations; they need the
/// login layer around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    (student::routes())
        .merge(tracks::routes())
        .merge(teacher::routes())
        .merge(reset::routes())
        .merge(stop::routes())
}

/// Logs a failed call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "attempts: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
