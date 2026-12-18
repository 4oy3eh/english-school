//! Cambridge exams as content: imported from the previous version's export
//! as drafts, previewed by a teacher with the answers, and published.
//!
//! - [`content`]: the stimulus and item types, shared by the importer and
//!   the API.
//! - [`import`]: `server import-exam`, the file check and the transaction.
//! - `teacher`: the `/api/exams` routes.

pub mod content;
pub mod import;
mod teacher;

use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;

pub use import::{ImportError, Imported, import_exam};

use crate::AppState;

/// Directory of the exams' pictures and recordings, relative to the working
/// directory (next to the embedded database's data).
pub const ASSETS_DIR: &str = ".data/assets";

/// Tag of the exam operations in the OpenAPI document.
const TAG: &str = "exams";

/// The exam routes with their OpenAPI operations; they need the login layer
/// around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    teacher::routes()
}

/// Logs a failed call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "exams: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
