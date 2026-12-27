//! `flag_student` and `withdraw_flag`: Claude Code's integrity review
//! written into the app (`docs/MCP.md`, group G, the "flags" level).
//!
//! - A review covers one part or the whole attempt; its signs are flags,
//!   and no sign says the part was reviewed and nothing was found.
//! - A later review of the same part, or of the whole attempt, replaces
//!   the flags before it; a flag can also be withdrawn with a reason.
//! - A flag never changes a mark or stops an attempt, and only teachers
//!   see it (`integrity::reviews`).
//! - Each call is journalled as a batch of one change, so `undo_action`
//!   puts it back: an undone review brings back the flags it replaced, an
//!   undone withdrawal brings back the flag.

mod raise;
mod withdraw;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::integrity::reviews::{Confidence, Sign};

pub use raise::run as flag_student;
pub use withdraw::{run as withdraw_flag, undo};

/// The most signs of one review.
pub const MAX_SIGNS: usize = 20;

/// The most characters of a sign's evidence.
pub const MAX_EVIDENCE: usize = 2000;

/// The input of `flag_student`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct FlagParams {
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
    /// The test's id.
    pub test: i64,
    /// The student's id.
    pub student: i64,
    /// The student's name as you expect it: a different name is refused.
    pub expect_name: String,
    /// The part reviewed: its `part_id` from `student_work`. Leave it out
    /// for a review of the whole attempt, which replaces every earlier flag
    /// of the attempt.
    pub part: Option<i64>,
    /// The signs found; empty when the part was reviewed and nothing was
    /// found.
    pub signs: Vec<SignInput>,
}

/// One sign found.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SignInput {
    /// The sign, as the `integrity-review` skill names it; `other` when
    /// none fits, the evidence saying which.
    pub sign: Sign,
    /// `low`, `medium` or `high`; never more.
    pub confidence: Confidence,
    /// What was seen, for the teacher: the moments, the numbers and the
    /// peers', in the language the owner writes to you.
    pub evidence: String,
    /// In a review of the whole attempt, the part the sign is in (its
    /// `part_id`); left out for a sign of the whole attempt, such as a
    /// second device. In a review of one part, leave it out.
    pub part: Option<i64>,
}

/// The answer of `flag_student`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct FlagAnswer {
    /// The review, for the journal.
    pub review_id: i64,
    /// The journal's change, for `undo_action`.
    pub change_id: i64,
    /// The student's name.
    pub student: String,
    /// The part reviewed; none for the whole attempt.
    pub part: Option<String>,
    /// The attempt's time still runs: the peers are not done, so review
    /// the whole attempt again once the test ends.
    pub during_test: bool,
    /// The flags raised.
    pub flags: Vec<RaisedFlag>,
    /// How many earlier flags this review replaced.
    pub replaced: usize,
    /// The teacher's page of the work, where the flags show.
    pub link: String,
}

/// A flag raised.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RaisedFlag {
    /// The flag, for `withdraw_flag`.
    pub flag_id: i64,
    /// The sign.
    pub sign: Sign,
    /// How sure.
    pub confidence: Confidence,
    /// The part; none for the whole attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

/// The input of `withdraw_flag`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct WithdrawParams {
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
    /// The flag, by the `flag_id` `flag_student` or a status tool gave.
    pub flag_id: i64,
    /// Why, in a sentence the teacher and the journal keep.
    pub reason: String,
}

/// The answer of `withdraw_flag`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WithdrawAnswer {
    /// The journal's change, for `undo_action`.
    pub change_id: i64,
    /// The flag withdrawn.
    pub flag_id: i64,
    /// Its sign.
    pub sign: Sign,
    /// The student's name.
    pub student: String,
    /// The teacher's page of the work.
    pub link: String,
}
