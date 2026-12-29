//! `import_exam_draft`, `edit_exam_draft` and `compose_exam_draft`: Claude
//! Code's level 2 writes (`docs/MCP.md`, groups D and E); and
//! `import_listening_clues`, an exam's Listening clue times, which only the
//! integrity review reads (step 12). They make and
//! change **drafts only**: an exam imported from the content folder or
//! composed of bank sections is a draft, and an edit goes to the exam's
//! draft, made from its current version when it has none, as the editor
//! does. A published version never changes, and nothing reaches a
//! student before a teacher publishes the draft in the app (domain rule 1).
//!
//! Each call is journalled in `mcp_actions` as a batch of one change and
//! is never undone: the teacher edits, discards or deletes a draft in the
//! app, and Claude Code can edit it again.

mod clues;
mod compose;
mod edit;
mod import;
mod outline;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;

use super::changes::{
    journal::{self, Entry},
    outcome::{Outcome, server},
};
use crate::ai::jobs::MAX_MODEL_ID;

pub use clues::run as import_listening_clues;
pub use compose::run as compose_exam_draft;
pub use edit::run as edit_exam_draft;
pub use import::run as import_exam_draft;
pub use outline::{DraftView, ProblemView, outline};

/// The most operations of one `edit_exam_draft` call.
pub const MAX_OPERATIONS: usize = 100;

/// The input of `import_exam_draft`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImportParams {
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
    /// The exam's folder in the content folder's `exams`, by its name only
    /// (such as `lsc-ge-a2plus-0900-2026-12-24`), never a path.
    pub folder: String,
}

/// The answer of `import_exam_draft`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ImportAnswer {
    /// The new exam, a draft; `edit_exam_draft` takes this id.
    pub exam_id: i64,
    /// The journal's change.
    pub change_id: i64,
    /// Its title.
    pub title: String,
    /// Sections stored.
    pub sections: usize,
    /// Questions stored.
    pub items: usize,
    /// Pictures and recordings copied.
    pub assets: usize,
    /// Listening questions given clue times from the folder's
    /// `assets-src/listening-clues.json`; 0 without one.
    pub clues: usize,
    /// What stops the draft from being published, with where it is; empty
    /// when the teacher can publish it after the preview.
    pub problems: Vec<ProblemView>,
    /// The teacher's preview, where the draft is checked and published.
    pub preview: String,
}

/// The input of `import_listening_clues`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CluesParams {
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
    /// The exam's folder in the content folder's `exams`, by its name only,
    /// never a path; its exam must be in the bank.
    pub folder: String,
}

/// The answer of `import_listening_clues`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CluesAnswer {
    /// The exam in the bank.
    pub exam_id: i64,
    /// The journal's change.
    pub change_id: i64,
    /// Questions given clues, counted once per version of the exam.
    pub items: usize,
    /// Clue moments stored.
    pub clues: usize,
    /// Questions whose clues were there before and were replaced.
    pub replaced: usize,
}

/// The input of `edit_exam_draft`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct EditParams {
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
    /// The exam's id, from `import_exam_draft` or the bank.
    pub exam_id: i64,
    /// Why, in a sentence the journal keeps.
    pub reason: String,
    /// The changes, in order, all or none; empty to read the draft's
    /// outline (making the draft when the exam has none).
    #[serde(default)]
    pub operations: Vec<Operation>,
    /// Items of the draft whose stored content should come back whole,
    /// to see every field before a `set_item`.
    #[serde(default)]
    pub show: Vec<i64>,
}

/// One change of a draft. Ids are the draft's own, as its outline lists
/// them: a draft made from a published version has new ids.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Operation {
    /// Sets fields of an item: each top-level field given replaces the
    /// stored one (send a list whole); the result must be an item.
    SetItem {
        /// The item.
        item_id: i64,
        /// The fields to set, such as `{"accepted": ["Tuesday", "tuesday"]}`.
        fields: Value,
    },
    /// Adds an item at the end of a section.
    AddItem {
        /// The section.
        section_id: i64,
        /// The item, in the exam file's format (`item_type`, `prompt`, the
        /// key).
        item: Value,
    },
    /// Removes an item.
    RemoveItem {
        /// The item.
        item_id: i64,
    },
    /// Puts the items of a section in a new order.
    OrderItems {
        /// The section.
        section_id: i64,
        /// Every item id of the section once, in the new order.
        item_ids: Vec<i64>,
    },
    /// Sets fields of a section: `title`, `skill`, `reported_skill` or
    /// `stimulus` (a stimulus whole, with its `kind`).
    SetSection {
        /// The section.
        section_id: i64,
        /// The fields to set.
        fields: Value,
    },
    /// Adds a section without items at the end of the draft.
    AddSection {
        /// `title`, `skill`, optional `reported_skill` and `stimulus`, in
        /// the exam file's format.
        section: Value,
    },
    /// Removes a section with its items.
    RemoveSection {
        /// The section.
        section_id: i64,
    },
    /// Puts the sections in a new order.
    OrderSections {
        /// Every section id of the draft once, in the new order.
        section_ids: Vec<i64>,
    },
}

/// The answer of `edit_exam_draft`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct EditAnswer {
    /// The journal's change; none when nothing was changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change_id: Option<i64>,
    /// The draft was made by this call, copied from the current version.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub made_draft: bool,
    /// What each `add_item` and `add_section` made, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub created: Vec<Created>,
    /// The draft after the changes.
    pub draft: DraftView,
    /// The stored content of the items asked for in `show`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contents: Vec<Value>,
}

/// What an operation added.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Created {
    /// Its place in `operations`, from 1.
    pub operation: usize,
    /// The new item's or section's id.
    pub id: i64,
}

/// The input of `compose_exam_draft`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ComposeParams {
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
    /// The new exam's title.
    pub title: String,
    /// Its level, such as `B2_FIRST`; every section comes from an exam of
    /// this level.
    pub level: String,
    /// Sections of the bank's published exams, by the ids
    /// `find_exam_parts` gives, in the order wanted.
    pub sections: Vec<i64>,
}

/// The answer of `compose_exam_draft`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ComposeAnswer {
    /// The journal's change.
    pub change_id: i64,
    /// Pictures and recordings copied into the new exam.
    pub files: usize,
    /// The minutes its papers get.
    pub minutes: String,
    /// The new draft: `edit_exam_draft` changes it, a teacher publishes it.
    pub draft: DraftView,
}

/// Refuses a missing or long model id.
fn checked_model(model_id: &str) -> Result<(), String> {
    let model = model_id.trim();
    if model.is_empty() || model.chars().count() > MAX_MODEL_ID {
        return Err(format!(
            "`model_id` must be your model id, 1 to {MAX_MODEL_ID} characters"
        ));
    }
    Ok(())
}

/// Journals one draft write of `kind` as a batch of one change; its id.
async fn journalled(
    connection: &mut PgConnection,
    (model_id, kind): (&str, &str),
    input: &impl Serialize,
    outcome: &Outcome,
) -> Result<i64, String> {
    let batch = journal::new_batch(connection, model_id.trim())
        .await
        .map_err(server("journal a draft"))?;
    let input = serde_json::to_value(input).map_err(server("journal a draft"))?;
    let entry = Entry {
        batch,
        position: 0,
        kind,
        input: &input,
        reason: &outcome.what,
        outcome,
    };
    journal::record(connection, entry)
        .await
        .map_err(server("journal a draft"))
}
