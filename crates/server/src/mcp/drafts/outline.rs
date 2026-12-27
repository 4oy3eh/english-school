//! The outline of an exam's current version, compact: its sections with
//! their ids and stimulus kind, each item's id, type, question and key as
//! words, and what stops it from being published. The stimulus texts and
//! the items' other fields stay out (`edit_exam_draft`'s `show` gives an
//! item whole), so a long exam fits an answer.

use schemars::JsonSchema;
use serde::Serialize;
use sqlx::PgConnection;

use crate::{
    db,
    exams::{Exam, Which, load_exam},
    mcp::shared::{exam_link, wire_name},
    results::feedback_prompt::{key_words, question},
};

/// An exam's current version.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DraftView {
    /// The exam.
    pub exam_id: i64,
    /// Its title.
    pub title: String,
    /// Its level, such as `A2_KEY`.
    pub level: String,
    /// `draft`; `published` only when the exam has no draft.
    pub state: String,
    /// The sections in order.
    pub sections: Vec<SectionView>,
    /// What stops the draft from being published; empty when the teacher
    /// can publish it after the preview.
    pub problems: Vec<ProblemView>,
    /// The teacher's preview, where the draft is checked and published.
    pub preview: String,
}

/// A section of the outline.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SectionView {
    /// The section.
    pub section_id: i64,
    /// Its title.
    pub title: String,
    /// Its paper's skill.
    pub skill: String,
    /// The stimulus's kind, such as `passage_text`.
    pub stimulus: String,
    /// The stimulus numbers the items: `order_items` is refused.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fixed_order: bool,
    /// Its items in order.
    pub items: Vec<ItemView>,
}

/// An item of the outline.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ItemView {
    /// The item.
    pub item_id: i64,
    /// Its type, such as `gap_fill`.
    pub item_type: String,
    /// The question, shortened, a choice's options by their words.
    pub question: String,
    /// The key as words; empty for what a person marks.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
}

/// Something that stops the draft from being published.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ProblemView {
    /// The section it is in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_id: Option<i64>,
    /// The item it is in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<i64>,
    /// What is wrong.
    pub reason: String,
}

/// The outline of exam `id`'s current version (the draft when it has one),
/// with links on `app`; `None` when the exam does not exist.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn outline(
    connection: &mut PgConnection,
    id: i64,
    app: &str,
) -> Result<Option<DraftView>, db::Error> {
    let exam = load_exam(connection, id, Which::Current).await?;
    Ok(exam.map(|exam| view(&exam, app)))
}

/// The outline of `exam`.
fn view(exam: &Exam, app: &str) -> DraftView {
    DraftView {
        exam_id: exam.id,
        title: exam.title.clone(),
        level: wire_name(&exam.level),
        state: wire_name(&exam.state),
        sections: (exam.sections.iter())
            .map(|section| SectionView {
                section_id: section.id,
                title: section.title.clone(),
                skill: wire_name(&section.skill),
                stimulus: tag(&section.stimulus, "kind"),
                fixed_order: section.fixed_order,
                items: (section.items.iter())
                    .map(|item| ItemView {
                        item_id: item.id,
                        item_type: tag(&item.item, "item_type"),
                        question: question(&item.item),
                        key: key_words(&item.item),
                    })
                    .collect(),
            })
            .collect(),
        problems: problems(exam),
        preview: exam_link(app, exam.id),
    }
}

/// The problems of `exam`.
pub fn problems(exam: &Exam) -> Vec<ProblemView> {
    (exam.problems.iter())
        .map(|problem| ProblemView {
            section_id: problem.section,
            item_id: problem.item,
            reason: problem.reason.clone(),
        })
        .collect()
}

/// The value of field `name` of `value` as JSON, such as an item's type.
fn tag(value: &impl Serialize, name: &str) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|json| json[name].as_str().map(str::to_owned))
        .unwrap_or_default()
}
