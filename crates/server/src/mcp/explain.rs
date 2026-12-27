//! `propose_explanation` (`docs/MCP.md`, group F, level 2): Claude Code's
//! explanation of why the key of one question is right, written in its own
//! context window, stored as a draft in the teacher's explanations review
//! (`explanations::proposed`) in one transaction with its journal entry.
//! Nothing reaches anyone before a teacher approves it there (domain rule
//! 1). `undo_action` withdraws the draft while no teacher has marked it.

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::{
    AppState,
    ai::jobs::MAX_MODEL_ID,
    explanations::{
        prompt::{Basis, Length, Texts},
        proposed::{self, Existing, Target, Withdrawal, Written},
    },
    grading::writing::words,
    mcp::{
        changes::{
            MAX_REASON,
            journal::{self, Action, Entry},
            outcome::{Outcome, assistant, server},
        },
        shared::{ToolResult, app_address, failed},
    },
};

/// The journal's kind of a proposal.
const KIND: &str = "propose_explanation";

/// The input of `propose_explanation`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ProposeParams {
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
    /// The question: its `item_id` from `student_work`.
    pub item: i64,
    /// `short`: at most 40 words in each language (60 at the most);
    /// `full`: at most 100 (150 at the most).
    pub length: Length,
    /// The same explanation in English, Ukrainian and Russian: why the key
    /// is right, and in one sentence why the wrong answer the students gave
    /// does not fit; about the question, never a student. Words quoted
    /// from the text stay in English.
    pub texts: Texts,
    /// The mistake behind it, for the journal: the wrong answer, how many
    /// gave it, the cause you found.
    pub reason: String,
}

/// The answer of `propose_explanation`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ProposeAnswer {
    /// The draft, as the review lists it (its job).
    pub draft_id: i64,
    /// The journal's change, for `undo_action`.
    pub change_id: i64,
    /// The exam's title.
    pub exam: String,
    /// Where the question is, such as "Reading Part 2, question 3".
    pub place: String,
    /// The language the teacher judges it in and a student would read it
    /// in: `en` from B2 up, else the school's.
    pub judged_in: String,
    /// Words of the text in that language.
    pub words: usize,
    /// The teacher's review, where it waits.
    pub link: String,
}

/// Stores the draft of `params` and commits it with its journal entry.
///
/// # Errors
///
/// The message for the model: a wrong input, a question the app does not
/// explain, one with a draft waiting or an explanation already, or the
/// server's failure. Nothing was stored then.
pub async fn run(state: &AppState, params: ProposeParams) -> ToolResult<ProposeAnswer> {
    let texts = checked(&params)?;
    let mut transaction = (state.pool.begin().await).map_err(server("start a proposal"))?;
    let asked_by = assistant(&mut transaction).await?;
    let target = (proposed::target(&mut transaction, params.item).await)
        .map_err(|error| failed("read a question", &*error))?
        .ok_or_else(|| {
            format!(
                "no question has id {}: `student_work` gives each question's `item_id`",
                params.item
            )
        })?;
    let seen = explainable(&target)?;
    refuse_existing(&mut transaction, &target, seen).await?;
    let written = Written {
        basis: seen,
        texts: &texts,
        length: params.length,
        model_id: params.model_id.trim(),
        asked_by,
    };
    let draft = (proposed::store(&mut transaction, &target, written).await)
        .map_err(|error| failed("store an explanation draft", &*error))?;
    let link = format!("{}/teacher/explanations", app_address(state));
    let what = format!(
        "explanation draft {draft} of {}, {}",
        target.exam_title, target.place
    );
    let outcome = Outcome::new(what, Some(link.clone()), json!({}), json!({ "job": draft }));
    let change_id = journalled(&mut transaction, &params, &outcome).await?;
    (transaction.commit().await).map_err(server("commit a proposal"))?;
    tracing::info!(draft, item = params.item, model = %params.model_id, "MCP explanation proposed");
    Ok(Json(ProposeAnswer {
        draft_id: draft,
        change_id,
        exam: target.exam_title,
        place: target.place,
        judged_in: target.language.as_str().to_owned(),
        words: words(texts.get(target.language)),
        link,
    }))
}

/// The texts of `params` trimmed, after refusing a missing model id or
/// reason, or a text empty or over its length.
fn checked(params: &ProposeParams) -> Result<Texts, String> {
    let model = params.model_id.trim();
    if model.is_empty() || model.chars().count() > MAX_MODEL_ID {
        return Err(format!(
            "`model_id` must be your model id, 1 to {MAX_MODEL_ID} characters"
        ));
    }
    let reason = params.reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON {
        return Err(format!(
            "`reason` must name the mistake behind it, in 1 to {MAX_REASON} characters"
        ));
    }
    params
        .texts
        .checked(Some(params.length.limit()))
        .map_err(|why| {
            format!(
                "`texts`: {why} for `length` {}; shorten it, or use `full` (at most {} words)",
                params.length.as_str(),
                Length::Full.limit()
            )
        })
}

/// What a draft of `target` explains; refused for a question in a draft
/// version or one the app does not explain.
fn explainable(target: &Target) -> Result<&Basis, String> {
    if !target.published {
        return Err(format!(
            "question {} ({}) is in a draft of {} that is not published: explain it once it is",
            target.item_id, target.place, target.exam_title
        ));
    }
    target.basis.as_ref().ok_or_else(|| {
        format!(
            "question {} ({}) cannot have an explanation: the app explains only Reading and Use \
             of English without pictures (no transcripts of recordings yet; no writing, \
             colouring or reasoning test); leave it out",
            target.item_id, target.place
        )
    })
}

/// Refuses a draft of `target` while one waits, an approved explanation is
/// current, or the teacher said it is not worth explaining.
async fn refuse_existing(
    connection: &mut PgConnection,
    target: &Target,
    seen: &Basis,
) -> Result<(), String> {
    let found = (proposed::existing(connection, target, seen).await)
        .map_err(|error| failed("read the question's explanations", &*error))?;
    let place = &target.place;
    match found {
        None => Ok(()),
        Some(Existing::Waiting { job_id, written }) => Err(if written {
            format!("draft {job_id} of {place} waits for the teacher already: leave it")
        } else {
            format!("the app's AI is writing draft {job_id} of {place}: leave it")
        }),
        Some(Existing::Approved { job_id, text }) => Err(format!(
            "{place} has an approved explanation already (draft {job_id}): “{text}”; it stays"
        )),
        Some(Existing::NotNeeded { job_id, comment }) => Err(format!(
            "the teacher marked draft {job_id} of {place} not worth explaining (“{comment}”): \
             do not propose it again"
        )),
    }
}

/// Journals the proposal as a batch of one change; the change's id.
async fn journalled(
    connection: &mut PgConnection,
    params: &ProposeParams,
    outcome: &Outcome,
) -> Result<i64, String> {
    let batch = journal::new_batch(connection, params.model_id.trim())
        .await
        .map_err(server("journal a proposal"))?;
    let input = serde_json::to_value(params).map_err(server("journal a proposal"))?;
    let entry = Entry {
        batch,
        position: 0,
        kind: KIND,
        input: &input,
        reason: &params.reason,
        outcome,
    };
    journal::record(connection, entry)
        .await
        .map_err(|error| failed("journal a proposal", &*error))
}

/// For `undo_action`: the draft of `action` withdrawn from the teacher's
/// review; refused once a teacher marked it.
///
/// # Errors
///
/// The message for the model: marked or withdrawn already, or the
/// server's failure.
pub async fn undo(connection: &mut PgConnection, action: &Action) -> Result<String, String> {
    let draft = (action.after.get("job").and_then(Value::as_i64))
        .ok_or_else(|| failed("read a journalled proposal", &"no `job` in `after`"))?;
    let withdrawal = (proposed::withdraw(connection, draft).await)
        .map_err(server("withdraw an explanation draft"))?;
    match withdrawal {
        Withdrawal::Withdrawn => Ok(format!(
            "explanation draft {draft} withdrawn from the teacher's review"
        )),
        Withdrawal::Marked => Err(format!(
            "a teacher marked explanation draft {draft} already: it stays"
        )),
        Withdrawal::AlreadyWithdrawn => {
            Err(format!("explanation draft {draft} was withdrawn already"))
        }
        Withdrawal::Unknown => Err(failed(
            "find a journalled explanation draft",
            &format!("no draft has job {draft}"),
        )),
    }
}
