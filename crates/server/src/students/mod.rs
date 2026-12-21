//! The teacher's "Students" section: student accounts and groups of
//! students.
//!
//! - `accounts`: the students, a new account, a new password, lifting the
//!   wait after failed logins ([`crate::throttle`]).
//! - `groups`: groups with a name, a level and their students; a group
//!   belongs to the school, so every teacher sees and changes it.

mod accounts;
mod groups;

use axum::http::StatusCode;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;

use crate::AppState;

/// Tag of the students and groups operations in the OpenAPI document.
const TAG: &str = "students";

/// The routes of students and groups with their OpenAPI operations; they
/// need the login layer around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .merge(accounts::routes())
        .merge(groups::routes())
}

/// Id of a created row.
#[derive(Serialize, ToSchema)]
struct Created {
    /// The new row's id.
    id: i64,
}

/// Logs a failed database call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "students: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
