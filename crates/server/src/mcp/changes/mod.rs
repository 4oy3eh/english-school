//! `apply_changes`, `check_changes` and `undo_action`: Claude Code's
//! writes, in batches the owner approves once (`docs/MCP.md`, "Levels").
//!
//! - A batch runs in one transaction: the first refusal rolls every
//!   change back, and the message names the change and what to fix.
//! - A change that names a student names the expected name too
//!   (`expect_name`): a wrong id is refused with both names.
//! - Every change is journalled (`mcp_actions`) with its reason and the
//!   value before it, which `undo_action` puts back.
//! - `check_changes` runs the same batch and rolls it back: what each
//!   change would do, for the owner to read before approving.
//! - The changes are made as Claude Code's own account (`role =
//!   'assistant'`) and call the same functions as the teacher's routes.

mod accounts;
mod batch;
mod feedback;
pub(super) mod journal;
mod marks;
mod members;
pub(super) mod outcome;
mod similar;
#[cfg(test)]
mod similar_tests;
mod time;
mod undo;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use batch::{apply, check};
pub use undo::{UndoAnswer, UndoParams, run as undo_action};

/// The most changes in one batch.
pub const MAX_CHANGES: usize = 100;

/// The most characters of a change's reason.
pub const MAX_REASON: usize = 1000;

/// The input of `apply_changes` and `check_changes`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
    /// The changes, made in this order, all or none.
    pub changes: Vec<ChangeInput>,
}

/// One change of a batch with its reason.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChangeInput {
    /// Why, in a sentence the owner reads before approving and the journal
    /// keeps.
    pub reason: String,
    /// What to change.
    pub change: Change,
}

/// What a change does.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    /// The marks of one item of a student's work, over the key's or the
    /// AI's; with `subscale`, the mark of that subscale of a Writing task.
    SetMark(SetMark),
    /// The key's marks of an item again, or with `subscale` the AI's mark
    /// of that subscale.
    ClearMark(ClearMark),
    /// The feedback for the report, as you wrote or rewrote it. It must be
    /// on the AI's last text of the work as it is now: after a mark change
    /// the text is stale, so finish the `attempt.feedback` job first.
    ApproveFeedback(ApproveFeedback),
    /// Minutes for a student's attempt; a stopped attempt can be resumed.
    /// Cannot be undone.
    GiveTime(GiveTime),
    /// Students added to or removed from a test; a student who joined
    /// stays.
    SetTestStudents(TestStudents),
    /// Students added to or removed from a group.
    SetGroupStudents(GroupStudents),
    /// A new student account without a password, which the student sets
    /// when picking their name from a test's list; optionally into groups
    /// and tests.
    AddStudent(AddStudent),
}

impl Change {
    /// The change's name, as the journal stores it.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::SetMark(_) => "set_mark",
            Self::ClearMark(_) => "clear_mark",
            Self::ApproveFeedback(_) => "approve_feedback",
            Self::GiveTime(_) => "give_time",
            Self::SetTestStudents(_) => "set_test_students",
            Self::SetGroupStudents(_) => "set_group_students",
            Self::AddStudent(_) => "add_student",
        }
    }
}

/// A student, with the name expected for the id.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Named {
    /// The student's id.
    pub student: i64,
    /// The student's name as you expect it: a different name refuses the
    /// whole batch.
    pub expect_name: String,
}

/// One student's work at one test.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WorkOf {
    /// The test's id.
    pub test: i64,
    /// The student.
    #[serde(flatten)]
    pub who: Named,
}

/// The input of `set_mark`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SetMark {
    /// Whose work.
    #[serde(flatten)]
    pub work: WorkOf,
    /// The item's id, as `student_work` gives it.
    pub item: i64,
    /// A subscale of a Writing task marked by subscales, such as `content`.
    pub subscale: Option<String>,
    /// From 0 to the item's maximum, halves allowed; a whole number for a
    /// subscale.
    pub marks: f64,
}

/// The input of `clear_mark`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ClearMark {
    /// Whose work.
    #[serde(flatten)]
    pub work: WorkOf,
    /// The item's id, as `student_work` gives it.
    pub item: i64,
    /// A subscale of a Writing task marked by subscales, such as `content`.
    pub subscale: Option<String>,
}

/// The input of `approve_feedback`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApproveFeedback {
    /// Whose work.
    #[serde(flatten)]
    pub work: WorkOf,
    /// `{"skills": [{"skill", "strengths", "weaknesses"}], "summary"}`:
    /// every skill of the work once, in its order, as `student_work` shows
    /// the AI's draft.
    pub feedback: Value,
}

/// The input of `give_time`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GiveTime {
    /// Whose attempt.
    #[serde(flatten)]
    pub work: WorkOf,
    /// 1 to 60.
    pub minutes: u16,
}

/// The input of `set_test_students`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TestStudents {
    /// The test's id.
    pub test: i64,
    /// Students to add.
    #[serde(default)]
    pub add: Vec<Named>,
    /// Students to remove; one who joined the test is refused.
    #[serde(default)]
    pub remove: Vec<Named>,
}

/// The input of `set_group_students`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GroupStudents {
    /// The group's id, as `list_students` gives it.
    pub group: i64,
    /// Students to add.
    #[serde(default)]
    pub add: Vec<Named>,
    /// Students to remove.
    #[serde(default)]
    pub remove: Vec<Named>,
}

/// The input of `add_student`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AddStudent {
    /// The student's name as the list of names shows it.
    pub name: String,
    /// Groups to put the student in.
    #[serde(default)]
    pub groups: Vec<i64>,
    /// Tests to give the student.
    #[serde(default)]
    pub tests: Vec<i64>,
}

/// The answer of `apply_changes` and `check_changes`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The changes were made (`apply_changes`), or only checked and rolled
    /// back (`check_changes`).
    pub applied: bool,
    /// The batch, for `undo_action`; none when only checked.
    pub batch_id: Option<i64>,
    /// Each change, in the order given.
    pub changes: Vec<Done>,
}

/// What one change did, or would do.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Done {
    /// The change, for `undo_action`; none when only checked.
    pub change_id: Option<i64>,
    /// The change's kind.
    pub kind: String,
    /// What it did, in words.
    pub what: String,
    /// The teacher's page of the work or the test.
    pub link: Option<String>,
    /// The values before.
    pub before: Value,
    /// The values after.
    pub after: Value,
    /// For `add_student`: existing students with a similar name; check the
    /// student is not one of them under another spelling.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub similar_names: Vec<String>,
    /// `undo_action` can put the values before back.
    pub undoable: bool,
}
