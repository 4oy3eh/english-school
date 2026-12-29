//! Cambridge exams as content: imported from the previous version's export
//! as drafts, edited, previewed by a teacher with the answers, and
//! published. An exam has content versions; a published one never changes.
//!
//! - [`content`]: levels, papers and the stimulus of a section, shared by
//!   the importer and the API.
//! - [`item`]: the item types with their answer keys and checks;
//!   [`drawing`]: the answer key of a drawing.
//! - [`exam`]: one version of an exam read back with its sections, items
//!   and what stops it from being published.
//! - [`import`]: `server import-exam`, the file check and the transaction;
//!   `upload`: the same import from the browser, with its size limits.
//! - [`clues`]: the Listening clue times stored with an exam's items from
//!   its folder's `listening-clues.json`.
//! - `export`: an exam as a `.zip` the import takes back.
//! - [`papers`]: the paper of a section and the minutes of each paper.
//! - `teacher`: the `/api/exams` routes that read;
//!   `manage`: those that unpublish, delete and set the minutes;
//!   `versions`: start a draft, publish it, copy an exam;
//!   `edit`: change the draft, through [`draft`];
//!   `files`: list an exam's files and upload a new one.
//! - `folder`: the content folder, its exams listed and imported by name.
//! - [`compose`]: a new exam's draft made of copies of bank sections.

pub mod clues;
pub mod compose;
pub mod content;
pub mod draft;
pub mod drawing;
mod edit;
pub mod exam;
mod export;
pub(crate) mod files;
mod folder;
pub mod import;
pub mod item;
mod manage;
pub mod papers;
mod teacher;
mod upload;
mod versions;

use axum::http::StatusCode;
use utoipa_axum::router::OpenApiRouter;

pub use exam::{Exam, ExamItem, Problem, Section, Which, load_exam};
pub use folder::{Lookup, find_exam};
pub use import::{
    AssetFiles, ImportError, Imported, Staged, import_exam, import_text, stage_exam, stage_text,
};
pub use upload::{FILE_LIMIT, UPLOAD_LIMIT};
pub use versions::{locked_draft, publish_draft};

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
        .merge(versions::routes())
        .merge(edit::routes())
        .merge(files::routes())
        .merge(folder::routes())
}

/// Logs a failed call of `operation` and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "exams: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}
