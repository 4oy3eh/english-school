//! `propose_key_answer`: one key check of a test, its proposals stored
//! waiting for the teacher, in one transaction with its journal entry; and
//! its undo.

use rmcp::Json;
use serde_json::{Value, json};
use sqlx::PgConnection;

use super::{MAX_ANSWER, MAX_PROPOSALS, ProposalInput, ProposeAnswer, ProposeParams, Proposed};
use crate::{
    AppState,
    ai::jobs::MAX_MODEL_ID,
    attempts::time::rfc3339,
    exams::item::Item,
    grading::normalize,
    mcp::{
        changes::{
            MAX_REASON,
            journal::{self, Action, Entry},
            outcome::{Outcome, server},
        },
        shared::{ToolResult, app_address, failed, test_link, test_title},
    },
    results::proposals::{Stored, given_wrong, proposals_of},
};

/// A proposal checked and ready to store.
struct Ready<'a> {
    /// As given.
    input: &'a ProposalInput,
    /// The gap's line.
    line: i64,
    /// The answer, its spaces tidied.
    answer: String,
    /// The answer normalised.
    normalized: String,
    /// How many students gave it.
    students: u32,
}

/// Stores the check of `params` and commits it with its journal entry.
///
/// # Errors
///
/// The message for the model: a wrong item or answer, an answer already
/// proposed, or the server's failure. Nothing was stored then.
pub async fn run(state: &AppState, params: ProposeParams) -> ToolResult<ProposeAnswer> {
    checked(&params)?;
    let mut transaction = (state.pool.begin().await).map_err(server("start a key check"))?;
    test_title(&mut transaction, params.test).await?;
    let existing = (proposals_of(&mut transaction, params.test).await)
        .map_err(server("read the proposals"))?;
    let mut ready: Vec<Ready> = Vec::with_capacity(params.proposals.len());
    for (position, input) in params.proposals.iter().enumerate() {
        let one = prepared(&mut transaction, params.test, input)
            .await
            .map_err(|message| format!("proposal {position}: {message}"))?;
        refuse_twice(&existing, &ready, &one).map_err(|m| format!("proposal {position}: {m}"))?;
        ready.push(one);
    }
    let (check, proposals) = store(&mut transaction, &params, &ready).await?;
    let link = test_link(&app_address(state), params.test);
    let ids: Vec<i64> = proposals.iter().map(|each| each.proposal_id).collect();
    let what = format!(
        "key check of test {}: {} proposal(s)",
        params.test,
        ids.len()
    );
    let outcome = Outcome::new(
        what,
        Some(link.clone()),
        json!({}),
        json!({ "check": check, "proposals": ids }),
    );
    let change_id = journalled(&mut transaction, &params, &outcome).await?;
    (transaction.commit().await).map_err(server("commit a key check"))?;
    tracing::info!(check, test = params.test, proposals = ids.len(), model = %params.model_id, "MCP key check stored");
    Ok(Json(ProposeAnswer {
        check_id: check,
        change_id,
        proposals,
        link,
    }))
}

/// Refuses a missing model id, too many proposals, or an empty or long
/// answer or reason.
fn checked(params: &ProposeParams) -> Result<(), String> {
    let model = params.model_id.trim();
    if model.is_empty() || model.chars().count() > MAX_MODEL_ID {
        return Err(format!(
            "`model_id` must be your model id, 1 to {MAX_MODEL_ID} characters"
        ));
    }
    if params.proposals.len() > MAX_PROPOSALS {
        return Err(format!("a check has at most {MAX_PROPOSALS} proposals"));
    }
    for (position, proposal) in params.proposals.iter().enumerate() {
        let answer = proposal.answer.trim();
        if answer.is_empty() || answer.chars().count() > MAX_ANSWER {
            return Err(format!(
                "proposal {position}: `answer` must be the student's answer, 1 to {MAX_ANSWER} characters"
            ));
        }
        let reason = proposal.reason.trim();
        if reason.is_empty() || reason.chars().count() > MAX_REASON {
            return Err(format!(
                "proposal {position}: `reason` must say why it should count, in 1 to {MAX_REASON} characters"
            ));
        }
    }
    Ok(())
}

/// `input` checked against test `test`: a gap the test's students sat,
/// and an answer one of them gave that the key marked wrong.
async fn prepared<'a>(
    connection: &mut PgConnection,
    test: i64,
    input: &'a ProposalInput,
) -> Result<Ready<'a>, String> {
    let row = sqlx::query!(
        r#"SELECT i.content, COALESCE(i.lineage, i.id) AS "line!" FROM exam_items i
           JOIN exam_sections s ON s.id = i.section_id
           WHERE i.id = $1 AND EXISTS (SELECT 1 FROM exam_attempts t
                                       WHERE t.assignment_id = $2 AND t.version_id = s.version_id
                                         AND t.replaced_at IS NULL)"#,
        input.item,
        test
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(server("read an item"))?
    .ok_or_else(|| {
        format!(
            "item {} is not a question of test {test}: `key_mismatches` gives the `item_id`",
            input.item
        )
    })?;
    let item: Item = serde_json::from_value(row.content).map_err(server("read an item"))?;
    if !matches!(item, Item::GapFill { .. }) {
        return Err(format!(
            "item {} is not a gap: only a gap's key takes a new answer",
            input.item
        ));
    }
    let answer = input
        .answer
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let normalized = normalize(&answer);
    let given = (given_wrong(connection, test, row.line, &normalized).await)
        .map_err(server("read the answers"))?;
    if given.is_empty() {
        return Err(format!(
            "no student of test {test} gave “{answer}” to item {} with the key marking it wrong; \
             give the answer as `key_mismatches` shows it, without the <student-text> tags",
            input.item
        ));
    }
    Ok(Ready {
        input,
        line: row.line,
        answer,
        normalized,
        students: u32::try_from(given.len()).unwrap_or(u32::MAX),
    })
}

/// Refuses `one` when the same answer to the same gap waits already, was
/// decided by the teacher, or comes twice in this check.
fn refuse_twice(existing: &[Stored], ready: &[Ready], one: &Ready) -> Result<(), String> {
    if ready
        .iter()
        .any(|each| each.line == one.line && each.normalized == one.normalized)
    {
        return Err("the same answer to the same gap twice in one check".to_owned());
    }
    let earlier = (existing.iter().rev()).find(|each| {
        each.line == one.line && each.normalized == one.normalized && each.status != "withdrawn"
    });
    match earlier {
        None => Ok(()),
        Some(each) if each.status == "waiting" => Err(format!(
            "“{}” waits for the teacher already (proposal {})",
            one.answer, each.id
        )),
        Some(each) => Err(format!(
            "the teacher {} “{}” already (proposal {}, {}): do not propose it again",
            each.status,
            one.answer,
            each.id,
            each.decided_ms.map_or_else(String::new, rfc3339)
        )),
    }
}

/// Stores the check of `params` and its `ready` proposals; the check's id
/// and the proposals stored.
async fn store(
    connection: &mut PgConnection,
    params: &ProposeParams,
    ready: &[Ready<'_>],
) -> Result<(i64, Vec<Proposed>), String> {
    let check = sqlx::query_scalar!(
        "INSERT INTO key_checks (assignment_id, model_id) VALUES ($1, $2) RETURNING id",
        params.test,
        params.model_id.trim()
    )
    .fetch_one(&mut *connection)
    .await
    .map_err(server("store a key check"))?;
    let mut proposals = Vec::with_capacity(ready.len());
    for one in ready {
        let id = sqlx::query_scalar!(
            "INSERT INTO key_proposals
                 (check_id, assignment_id, item_id, line, answer, normalized, reason)
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
            check,
            params.test,
            one.input.item,
            one.line,
            one.answer,
            one.normalized,
            one.input.reason.trim()
        )
        .fetch_one(&mut *connection)
        .await
        .map_err(server("store a key proposal"))?;
        proposals.push(Proposed {
            proposal_id: id,
            item_id: one.input.item,
            students: one.students,
        });
    }
    Ok((check, proposals))
}

/// Journals the check as a batch of one change; the change's id.
async fn journalled(
    connection: &mut PgConnection,
    params: &ProposeParams,
    outcome: &Outcome,
) -> Result<i64, String> {
    let batch = journal::new_batch(connection, params.model_id.trim())
        .await
        .map_err(server("journal a key check"))?;
    let input = serde_json::to_value(params).map_err(server("journal a key check"))?;
    let entry = Entry {
        batch,
        position: 0,
        kind: "propose_key_answer",
        input: &input,
        reason: &outcome.what,
        outcome,
    };
    journal::record(connection, entry)
        .await
        .map_err(server("journal a key check"))
}

/// For `undo_action`: the check of `action` undone and its waiting
/// proposals withdrawn; refused once the teacher decided one of them.
///
/// # Errors
///
/// The message for the model: decided already, undone already, or the
/// server's failure.
pub async fn undo(connection: &mut PgConnection, action: &Action) -> Result<String, String> {
    let check = (action.after.get("check").and_then(Value::as_i64))
        .ok_or_else(|| failed("read a journalled key check", &"no `check` in `after`"))?;
    let decided = sqlx::query_scalar!(
        "SELECT id FROM key_proposals
         WHERE check_id = $1 AND status IN ('approved', 'rejected') ORDER BY id LIMIT 1",
        check
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(server("read a key check"))?;
    if let Some(proposal) = decided {
        return Err(format!(
            "the teacher decided proposal {proposal} of key check {check} already: it stays"
        ));
    }
    let done = sqlx::query!(
        "UPDATE key_checks SET undone_at = now() WHERE id = $1 AND undone_at IS NULL",
        check
    )
    .execute(&mut *connection)
    .await
    .map_err(server("undo a key check"))?;
    if done.rows_affected() != 1 {
        return Err(format!("key check {check} was undone already"));
    }
    let withdrawn = sqlx::query!(
        "UPDATE key_proposals SET status = 'withdrawn' WHERE check_id = $1 AND status = 'waiting'",
        check
    )
    .execute(connection)
    .await
    .map_err(server("withdraw key proposals"))?;
    Ok(format!(
        "key check {check} undone: {} proposal(s) withdrawn",
        withdrawn.rows_affected()
    ))
}
