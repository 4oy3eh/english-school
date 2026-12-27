//! `key_mismatches` and `propose_key_answer` (`docs/MCP.md`, group B, step
//! 5): the gap answers the key marked wrong, grouped across students, and
//! Claude Code's check of them: the answers that should count, proposed
//! for the teacher. A proposal never changes the key; the teacher approves
//! or rejects it on the test's results (`results::proposals`).
//!
//! - One `propose_key_answer` call is one *key check* of a test; an empty
//!   list records that the wrong answers were read and none should count,
//!   so `pipeline_status` can tell a checked work from one never checked
//!   ([`state`]).
//! - Each call is journalled as a batch of one change; `undo_action`
//!   withdraws the check and its proposals still waiting.

mod mismatches;
mod propose;
pub mod state;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use mismatches::run as key_mismatches;
pub use propose::{run as propose_key_answer, undo};

/// The most proposals of one check.
pub const MAX_PROPOSALS: usize = 50;

/// The most characters of a proposed answer.
pub const MAX_ANSWER: usize = 200;

/// The input of `key_mismatches`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct MismatchParams {
    /// The test's id, from `list_tests`.
    pub test_id: i64,
    /// One student's id; left out for every student of the test.
    pub student_id: Option<i64>,
}

/// The answer of `key_mismatches`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MismatchAnswer {
    /// The test's id.
    pub test_id: i64,
    /// Its title.
    pub title: String,
    /// The id in the `<student-text-ID>` tags around the answers.
    pub fence: String,
    /// When the test's key was last checked (`propose_key_answer`), local;
    /// none when never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_check: Option<String>,
    /// Students whose work is not marked yet, so their answers are not
    /// here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_marked: Vec<String>,
    /// Each gap with answers the key marked wrong, in exam order.
    pub gaps: Vec<GapMismatch>,
    /// The teacher's page of the test's results, where proposals wait.
    pub link: String,
}

/// A gap and the wrong answers given to it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GapMismatch {
    /// The item's id, for `propose_key_answer`.
    pub item_id: i64,
    /// The part it is in (its section id).
    pub part_id: i64,
    /// Where it is, such as "Listening Part 1, question 3".
    pub place: String,
    /// The question, shortened.
    pub question: String,
    /// The key's right answers, ` / ` between them.
    pub key: String,
    /// Misspellings the key accepts too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accepted_variants: Vec<String>,
    /// The wrong answers, the most given first; answers that differ only
    /// in case, spaces or typography are one.
    pub answers: Vec<WrongAnswer>,
}

/// One wrong answer and who gave it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WrongAnswer {
    /// The answer, fenced: propose it without the tags.
    pub answer: String,
    /// How many students gave it.
    pub count: u32,
    /// Their usernames.
    pub students: Vec<String>,
    /// The last proposal of this answer: its id and `waiting`, `approved`
    /// or `rejected` (the teacher decided; do not propose it again).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposal: Option<ProposalState>,
}

/// A proposal and where it stands.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ProposalState {
    /// The proposal's id.
    pub proposal_id: i64,
    /// `waiting`, `approved` or `rejected`.
    pub status: String,
}

/// The input of `propose_key_answer`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ProposeParams {
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
    /// The test's id.
    pub test: i64,
    /// The answers that should count; empty when you read the wrong
    /// answers and none should.
    pub proposals: Vec<ProposalInput>,
}

/// One answer proposed for the key.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ProposalInput {
    /// The gap: its `item_id` from `key_mismatches`.
    pub item: i64,
    /// The answer as a student wrote it, without the `<student-text>`
    /// tags.
    pub answer: String,
    /// Why it should count, for the teacher, in the language the owner
    /// writes to you: such as a Listening word that sounds the same.
    pub reason: String,
}

/// The answer of `propose_key_answer`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ProposeAnswer {
    /// The check, for the journal.
    pub check_id: i64,
    /// The journal's change, for `undo_action`.
    pub change_id: i64,
    /// The proposals stored, each waiting for the teacher.
    pub proposals: Vec<Proposed>,
    /// The teacher's page of the test's results, where they wait.
    pub link: String,
}

/// A proposal stored.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Proposed {
    /// The proposal's id.
    pub proposal_id: i64,
    /// The gap.
    pub item_id: i64,
    /// How many students of the test gave the answer.
    pub students: u32,
}
