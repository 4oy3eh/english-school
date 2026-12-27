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
mod attempts;
mod batch;
mod feedback;
pub(super) mod journal;
mod lessons;

mod logins;
mod marks;
mod members;
pub(super) mod outcome;
mod roster;
mod similar;
#[cfg(test)]
mod similar_tests;
mod tests;
mod time;
mod times;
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
    /// A new test on a published exam for students or a group, in a window
    /// or on site. Undone while nobody joined it.
    CreateTest(CreateTest),
    /// A lesson room on a published exam for students or a group, run by a
    /// teacher: a mock exam (an on-site test) or answered together. It
    /// opens once the batch is applied. Cannot be undone: the teacher ends
    /// it in the app.
    OpenLesson(OpenLesson),
    /// When a test in a window opens and closes, or an on-site test started
    /// now or stopped. Shows how many students are writing now. A stop
    /// cannot be undone.
    SetTestTimes(SetTestTimes),

    /// A new empty attempt for the student at the test: the current one
    /// is kept, marked replaced, and stays readable (`student_work` with
    /// `attempt`); the student starts again from their list of tests,
    /// which must be open. Undone while the student has not started again.
    ResetAttempt(WorkOf),
    /// A forgotten password: it goes, the student's sessions end, and the
    /// student picks the name again on a test's link and sets a new one.
    /// No password is given or shown. Cannot be undone.
    FreeStudentName(Named),
    /// Lifts the wait of the student's logins after failed ones in a row.
    /// Cannot be undone.
    UnlockStudent(Named),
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
            Self::CreateTest(_) => "create_test",
            Self::OpenLesson(_) => "open_lesson",
            Self::SetTestTimes(_) => "set_test_times",

            Self::ResetAttempt(_) => "reset_attempt",
            Self::FreeStudentName(_) => "free_student_name",
            Self::UnlockStudent(_) => "unlock_student",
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

/// Who sits a test or joins a lesson: students, a group's students now,
/// or both; at least one student.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Sitters {
    /// Students, each with the name you expect.
    #[serde(default)]
    pub students: Vec<Named>,
    /// A group, by the id `list_students` gives: its students now (a later
    /// change of the group does not follow).
    pub group: Option<i64>,
}

/// The input of `create_test`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreateTest {
    /// Title, such as "A2 Key for group 1".
    pub title: String,
    /// The exam's id; it must be published.
    pub exam: i64,
    /// The papers sat, such as `["listening"]`; left out: every paper of the
    /// exam.
    #[serde(default)]
    pub papers: Vec<String>,
    /// The whole test's minutes, 1 to 600; left out: the exam's minutes of
    /// the papers.
    pub minutes: Option<u16>,
    /// Who sits it.
    #[serde(flatten)]
    pub who: Sitters,
    /// `true`: everyone at once, on site; the test waits for "Start now"
    /// (`set_test_times`) and has no window. Left out: in a window, from
    /// `opens` until `closes`, each student starting when they like.
    #[serde(default)]
    pub on_site: bool,
    /// In a window: students join from this time: `now`, or
    /// `YYYY-MM-DD HH:MM` in the school's local time, optionally with an
    /// offset such as `+02:00`.
    pub opens: Option<String>,
    /// In a window: until before this time, in the same form, after `opens`
    /// and later than now.
    pub closes: Option<String>,
    /// In a window: the readable part of the students' link, lowercase
    /// latin letters and digits joined by dashes, such as `a2-0900`; left
    /// out: the exam's level.
    pub link_name: Option<String>,
}

/// How a lesson's room answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LessonMode {
    /// Every student sits the papers alone as an on-site test with its
    /// server timer, then the room checks together.
    MockExam,
    /// One answer per question for the whole room, no timer.
    Together,
}

/// Who moves through the parts of a mock exam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LessonPace {
    /// Each student moves freely, as in a test.
    Student,
    /// Every student sees the part the teacher shows.
    Teacher,
}

/// Who may switch parts, play and check in a lesson answered together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LessonControl {
    /// Only the teacher.
    Teacher,
    /// The teacher and every student.
    Everyone,
}

/// The input of `open_lesson`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OpenLesson {
    /// The exam's id; it must be published.
    pub exam: i64,
    /// Who joins.
    #[serde(flatten)]
    pub who: Sitters,
    /// `mock_exam` or `together`.
    pub mode: LessonMode,
    /// A mock exam: the papers sat; left out: every paper of the exam.
    #[serde(default)]
    pub papers: Vec<String>,
    /// A mock exam: the minutes, 1 to 600; left out: the exam's minutes of
    /// the papers.
    pub minutes: Option<u16>,
    /// A mock exam: `student` (left out) or `teacher`.
    pub pace: Option<LessonPace>,
    /// Answered together: `teacher` (left out) or `everyone`.
    pub control: Option<LessonControl>,
    /// The username of the teacher who runs the room; left out: the only
    /// teacher account.
    pub teacher: Option<String>,
}

/// What `set_test_times` does to an on-site test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OnSiteAction {
    /// Everyone's time starts now.
    StartNow,
    /// Every attempt still running is handed in and the test closes.
    Stop,
}

/// The input of `set_test_times`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SetTestTimes {
    /// The test's id.
    pub test: i64,
    /// A test in a window: when it opens, `now` or `YYYY-MM-DD HH:MM` in the
    /// school's local time (an offset such as `+02:00` allowed); left out:
    /// as it is.
    pub opens: Option<String>,
    /// A test in a window: when it closes, in the same form; `now` closes
    /// it at once and ends the time of every student writing; left out: as
    /// it is.
    pub closes: Option<String>,
    /// An on-site test: `start_now` or `stop`.
    pub on_site: Option<OnSiteAction>,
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
