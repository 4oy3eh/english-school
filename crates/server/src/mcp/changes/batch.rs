//! A batch of changes in one transaction: checked, made in order,
//! journalled, then committed (`apply_changes`) or rolled back
//! (`check_changes`).

use rmcp::Json;
use sqlx::PgConnection;

use super::{
    Answer, Change, ChangeInput, Done, MAX_CHANGES, MAX_REASON, Params, accounts, feedback,
    journal::{self, Entry},
    marks, members,
    outcome::{Context, Outcome, assistant, server},
    time,
};
use crate::{
    AppState,
    ai::jobs::MAX_MODEL_ID,
    mcp::shared::{ToolResult, app_address},
};

/// Makes the changes of `params` and commits them, all or none.
///
/// # Errors
///
/// The message for the model: which change was refused and why, or the
/// server's failure. Nothing was changed then.
pub async fn apply(state: &AppState, params: Params) -> ToolResult<Answer> {
    run(state, params, true).await
}

/// Makes the changes of `params` and rolls them back: what each would do.
///
/// # Errors
///
/// The message for the model: which change would be refused and why, or
/// the server's failure.
pub async fn check(state: &AppState, params: Params) -> ToolResult<Answer> {
    run(state, params, false).await
}

/// Runs the batch, committing it when `commit`.
async fn run(state: &AppState, params: Params, commit: bool) -> ToolResult<Answer> {
    checked(&params)?;
    let mut transaction = (state.pool.begin().await).map_err(server("start a batch"))?;
    let context = Context {
        app: app_address(state),
        assistant: assistant(&mut transaction).await?,
        lessons: state.lessons.clone(),
    };
    let batch = journal::new_batch(&mut transaction, params.model_id.trim())
        .await
        .map_err(server("journal a batch"))?;
    let mut changes = Vec::with_capacity(params.changes.len());
    let mut tests_changed = Vec::new();
    for (position, input) in params.changes.iter().enumerate() {
        let (done, test) = one(&mut transaction, &context, batch, position, input)
            .await
            .map_err(|message| {
                format!(
                    "change {position} ({}) refused: {message}; nothing was changed",
                    input.change.kind()
                )
            })?;
        changes.push(done);
        tests_changed.extend(test);
    }
    if !commit {
        for done in &mut changes {
            done.change_id = None;
        }
        return Ok(Json(Answer {
            applied: false,
            batch_id: None,
            changes,
        }));
    }
    transaction
        .commit()
        .await
        .map_err(server("commit a batch"))?;
    for test in tests_changed {
        state.lessons.test_changed(test);
    }
    tracing::info!(batch, changes = changes.len(), model = %params.model_id, "MCP batch applied");
    Ok(Json(Answer {
        applied: true,
        batch_id: Some(batch),
        changes,
    }))
}

/// Refuses an empty or oversized batch, a missing model id or reason.
fn checked(params: &Params) -> Result<(), String> {
    let model = params.model_id.trim();
    if model.is_empty() || model.chars().count() > MAX_MODEL_ID {
        return Err(format!(
            "`model_id` must be your model id, 1 to {MAX_MODEL_ID} characters"
        ));
    }
    if params.changes.is_empty() || params.changes.len() > MAX_CHANGES {
        return Err(format!("a batch has 1 to {MAX_CHANGES} changes"));
    }
    let short = |input: &ChangeInput| {
        let reason = input.reason.trim();
        reason.is_empty() || reason.chars().count() > MAX_REASON
    };
    if let Some(position) = params.changes.iter().position(short) {
        return Err(format!(
            "change {position}: `reason` must say why, in 1 to {MAX_REASON} characters"
        ));
    }
    Ok(())
}

/// Makes and journals change `input` at `position` of `batch`: what it did,
/// and the test whose lesson room is told once committed.
async fn one(
    connection: &mut PgConnection,
    context: &Context,
    batch: i64,
    position: usize,
    input: &ChangeInput,
) -> Result<(Done, Option<i64>), String> {
    let outcome = made(connection, context, &input.change).await?;
    let given = serde_json::to_value(&input.change).map_err(server("journal a change"))?;
    let entry = Entry {
        batch,
        position,
        kind: input.change.kind(),
        input: &given,
        reason: &input.reason,
        outcome: &outcome,
    };
    let id = journal::record(connection, entry)
        .await
        .map_err(server("journal a change"))?;
    let done = Done {
        change_id: Some(id),
        kind: input.change.kind().to_owned(),
        what: outcome.what,
        link: outcome.link,
        before: outcome.before,
        after: outcome.after,
        similar_names: outcome.similar_names,
        undoable: outcome.undoable,
    };
    Ok((done, outcome.test_changed))
}

/// Makes `change`.
async fn made(
    connection: &mut PgConnection,
    context: &Context,
    change: &Change,
) -> Result<Outcome, String> {
    match change {
        Change::SetMark(input) => marks::set(connection, context, input).await,
        Change::ClearMark(input) => marks::clear(connection, context, input).await,
        Change::ApproveFeedback(input) => feedback::approve(connection, context, input).await,
        Change::GiveTime(input) => time::give(connection, context, input).await,
        Change::SetTestStudents(input) => members::of_test(connection, context, input).await,
        Change::SetGroupStudents(input) => members::of_group(connection, input).await,
        Change::AddStudent(input) => accounts::add(connection, input).await,
    }
}
