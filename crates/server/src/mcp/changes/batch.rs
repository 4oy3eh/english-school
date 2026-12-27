//! A batch of changes in one transaction: checked, made in order,
//! journalled, then committed (`apply_changes`) or rolled back
//! (`check_changes`).

use rmcp::Json;
use sqlx::PgConnection;

use super::{
    Answer, Change, ChangeInput, Done, MAX_CHANGES, MAX_REASON, Params, accounts, attempts,
    feedback,
    journal::{self, Entry},
    lessons, logins, marks, members,
    outcome::{AfterCommit, Context, Outcome, assistant, server},
    tests, time, times,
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
        logins: state.login_throttle.clone(),
    };
    let batch = journal::new_batch(&mut transaction, params.model_id.trim())
        .await
        .map_err(server("journal a batch"))?;
    let mut made = made_all(&mut transaction, &context, batch, &params).await?;
    if !commit {
        for done in &mut made.changes {
            done.change_id = None;
        }
        return Ok(Json(Answer {
            applied: false,
            batch_id: None,
            changes: made.changes,
        }));
    }
    transaction
        .commit()
        .await
        .map_err(server("commit a batch"))?;
    for test in made.tests_changed {
        state.lessons.test_changed(test);
    }
    for (position, effect) in made.after_commit {
        if let Some(done) = made.changes.get_mut(position) {
            made_after_commit(state, &context.app, done, effect);
        }
    }
    let changes = made.changes;
    tracing::info!(batch, changes = changes.len(), model = %params.model_id, "MCP batch applied");
    Ok(Json(Answer {
        applied: true,
        batch_id: Some(batch),
        changes,
    }))
}

/// What the changes of a batch did, before it is committed.
struct Made {
    /// Each change, in order.
    changes: Vec<Done>,
    /// The tests whose lesson rooms are told once committed.
    tests_changed: Vec<i64>,
    /// What the app's memory does once committed, by the change's place.
    after_commit: Vec<(usize, AfterCommit)>,
}

/// Makes and journals every change of `params` in order; the first
/// refusal names the change.
async fn made_all(
    connection: &mut PgConnection,
    context: &Context,
    batch: i64,
    params: &Params,
) -> Result<Made, String> {
    let mut made = Made {
        changes: Vec::with_capacity(params.changes.len()),
        tests_changed: Vec::new(),
        after_commit: Vec::new(),
    };
    for (position, input) in params.changes.iter().enumerate() {
        let (done, test, effect) = one(connection, context, batch, position, input)
            .await
            .map_err(|message| {
                format!(
                    "change {position} ({}) refused: {message}; nothing was changed",
                    input.change.kind()
                )
            })?;
        made.changes.push(done);
        made.tests_changed.extend(test);
        made.after_commit
            .extend(effect.map(|effect| (position, effect)));
    }
    Ok(made)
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

/// What the app's memory does for `done` once committed: a stopped test
/// told to its room, a lesson room opened (its link put in `done`), a
/// student's failed logins forgotten.
fn made_after_commit(state: &AppState, app: &str, done: &mut Done, effect: AfterCommit) {
    match effect {
        AfterCommit::TestStopped(test) => state.lessons.test_stopped(test),
        AfterCommit::OpenRoom(setup) => {
            let room = state.lessons.open(*setup);
            let link = format!("{app}/lessons/{}", room.id);
            tracing::info!(lesson = room.id, exam = room.exam.id, "MCP lesson opened");
            done.what = format!("{}; the room is open: {link}", done.what);
            done.link = Some(link);
        }
        AfterCommit::ClearLogin(username) => state.login_throttle.clear(&username),
    }
}

/// Makes and journals change `input` at `position` of `batch`: what it did,
/// the test whose lesson room is told once committed, and what the app's
/// memory does then.
async fn one(
    connection: &mut PgConnection,
    context: &Context,
    batch: i64,
    position: usize,
    input: &ChangeInput,
) -> Result<(Done, Option<i64>, Option<AfterCommit>), String> {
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
    Ok((done, outcome.test_changed, outcome.after_commit))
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
        Change::CreateTest(input) => tests::create(connection, context, input).await,
        Change::OpenLesson(input) => lessons::open(connection, context, input).await,
        Change::SetTestTimes(input) => times::set(connection, context, input).await,

        Change::ResetAttempt(work) => attempts::reset(connection, context, work).await,
        Change::FreeStudentName(who) => logins::free(connection, who).await,
        Change::UnlockStudent(who) => logins::unlock(connection, context, who).await,
    }
}
