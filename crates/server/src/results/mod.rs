//! The results of attempts (step 3.3): grading once an attempt's time
//! stopped, the answer events of domain rule 3, and the teacher's results.
//! The marking rules are in [`crate::grading`]; `docs/DECISIONS.md`,
//! "Grading".
//!
//! - `marks`: the marks of an attempt and its answer events as pure
//!   functions, tested in `marks_tests.rs`;
//! - [`job`]: grading in the database, at a submit and by the sweep;
//! - [`table`]: a test's results, a row per student;
//! - [`csv`]: the same rows as a CSV file;
//! - [`work`]: one student's work, the answers beside the key;
//! - [`scale`]: the approximate Cambridge English Scale score of a work;
//! - [`change`]: the teacher's marks and the "choose one" task that counts;
//! - [`to_key`]: "Add this answer to the key";
//! - [`proposals`]: the answers Claude Code proposed for the key, which
//!   the teacher approves (through [`to_key`]) or rejects;
//! - [`writing`]: writing marked by AI on its Cambridge scale;
//! - [`feedback`]: the feedback by skill on a work, written by AI and
//!   approved by the teacher; its prompt and check in [`feedback_prompt`].

pub mod change;
pub mod csv;
pub mod feedback;
pub mod feedback_prompt;
pub mod job;
mod marks;
pub mod proposals;
pub mod scale;
pub mod table;
pub mod to_key;
pub mod work;
pub mod writing;

#[cfg(test)]
#[path = "feedback_tests.rs"]
mod feedback_tests;
#[cfg(test)]
#[path = "marks_tests.rs"]
mod marks_tests;
#[cfg(test)]
#[path = "scale_tests.rs"]
mod scale_tests;

use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;

pub use job::{grade_if_due, sweep, sweep_forever};

use crate::AppState;

/// Tag of the results operations in the OpenAPI document.
const TAG: &str = "results";

/// The teacher's routes of results with their OpenAPI operations; they need
/// the login layer around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    table::routes()
        .merge(csv::routes())
        .merge(work::routes())
        .merge(change::routes())
        .merge(to_key::routes())
        .merge(proposals::routes())
        .merge(feedback::routes())
}

/// Logs a failed call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "results: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
