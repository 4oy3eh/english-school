//! Cambridge exams as content: imported from the previous version's export
//! as drafts, previewed by a teacher with the answers, and published.
//!
//! - [`content`]: levels, papers and the stimulus of a section, shared by
//!   the importer and the API.
//! - [`item`]: the item types with their answer keys and checks;
//!   [`drawing`]: the answer key of a drawing.
//! - [`exam`]: one exam read back with its sections and items.
//! - [`import`]: `server import-exam`, the file check and the transaction;
//!   `upload`: the same import from the browser, with its size limits.
//! - `export`: an exam as a `.zip` the import takes back.
//! - [`papers`]: the paper of a section and the minutes of each paper.
//! - `teacher`: the `/api/exams` routes that read and publish;
//!   `manage`: those that unpublish, delete and set the minutes.

pub mod content;
pub mod drawing;
pub mod exam;
mod export;
pub mod import;
pub mod item;
mod manage;
pub mod papers;
mod teacher;
mod upload;

use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;

pub use exam::{Exam, ExamItem, Section, load_exam};
pub use import::{AssetFiles, ImportError, Imported, import_exam, import_text};
pub use upload::{FILE_LIMIT, UPLOAD_LIMIT};

use crate::AppState;

/// Directory of the exams' pictures and recordings inside the server's data
/// directory ([`crate::data_dir`]), next to the embedded database's data.
pub const ASSETS_DIR: &str = "assets";

/// Tag of the exam operations in the OpenAPI document.
const TAG: &str = "exams";

/// The exam routes with their OpenAPI operations; they need the login layer
/// around the router.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    teacher::routes()
        .merge(manage::routes())
        .merge(upload::routes())
        .merge(export::routes())
}

/// Logs a failed call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "exams: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
