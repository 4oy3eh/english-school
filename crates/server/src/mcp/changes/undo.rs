//! `undo_action`: one change or a whole batch put back to the values
//! before it, the last change first, all or none. A change whose values
//! something else altered since is refused. `give_time`,
//! `free_student_name` and `unlock_student` are never undone; in a batch
//! they are kept and the answer says so. The flags' writes
//! (`flag_student`, `withdraw_flag`) are undone by `mcp::flags::undo`, a
//! key check (`propose_key_answer`) by `mcp::key::undo`, an explanation
//! draft (`propose_explanation`) by `mcp::explain::undo`. The drafts' writes
//! (`import_exam_draft`, `edit_exam_draft`, `compose_exam_draft`) are never
//! undone: a draft reaches no student, and it is edited again or discarded.
//! Nor is `import_listening_clues`: calling it again replaces the clues.
//! Nor are `open_lesson` (the teacher ends the room) and a `set_test_times`
//! that stopped a test.

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;

use super::{
    Change, MAX_REASON, accounts, attempts, feedback,
    journal::{self, Action},
    marks, members,
    outcome::{Context, assistant, server},
    tests, times,
};
use crate::{
    AppState,
    ai::jobs::MAX_MODEL_ID,
    mcp::{
        explain, flags, key,
        shared::{ToolResult, app_address},
    },
};

/// The input of `undo_action`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct UndoParams {
    /// One change, by the `change_id` `apply_changes` gave; or give
    /// `batch_id`.
    pub change_id: Option<i64>,
    /// Every change of a batch, by the `batch_id` `apply_changes` gave.
    pub batch_id: Option<i64>,
    /// Why, in a sentence the journal keeps.
    pub reason: String,
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
}

/// The answer of `undo_action`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct UndoAnswer {
    /// The changes undone, the last first.
    pub undone: Vec<Undone>,
    /// The changes of the batch left as they are, with why.
    pub kept: Vec<Kept>,
}

/// A change undone.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Undone {
    /// The change.
    pub change_id: i64,
    /// Its kind.
    pub kind: String,
    /// What the undo did, in words.
    pub what: String,
}

/// A change of the batch left as it is.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Kept {
    /// The change.
    pub change_id: i64,
    /// Its kind.
    pub kind: String,
    /// Why it is kept.
    pub why: String,
}

/// Undoes the change or the batch of `params`, all or none.
///
/// # Errors
///
/// The message for the model: no such change, one changed since, or the
/// server's failure. Nothing was undone then.
pub async fn run(state: &AppState, params: UndoParams) -> ToolResult<UndoAnswer> {
    checked(&params)?;
    let mut transaction = (state.pool.begin().await).map_err(server("start an undo"))?;
    let context = Context {
        app: app_address(state),
        assistant: assistant(&mut transaction).await?,
        lessons: state.lessons.clone(),
        logins: state.login_throttle.clone(),
    };
    let actions = journal::actions(&mut transaction, params.change_id, params.batch_id)
        .await
        .map_err(server("read the journal"))?;
    if actions.is_empty() {
        return Err(match params.change_id {
            Some(id) => format!("no change has id {id}"),
            None => format!("no batch has id {}", params.batch_id.unwrap_or_default()),
        });
    }
    let answer = undo_all(&mut transaction, &context, actions, &params).await?;
    transaction
        .commit()
        .await
        .map_err(server("commit an undo"))?;
    tracing::info!(undone = answer.undone.len(), model = %params.model_id, "MCP undo applied");
    Ok(Json(answer))
}

/// Undoes `actions`, the last first, and journals each undo; refused
/// whole when one cannot be undone.
async fn undo_all(
    connection: &mut PgConnection,
    context: &Context,
    actions: Vec<Action>,
    params: &UndoParams,
) -> Result<UndoAnswer, String> {
    let single = params.change_id.is_some();
    let mut answer = UndoAnswer {
        undone: Vec::new(),
        kept: Vec::new(),
    };
    for action in actions {
        if let Some(why) = kept_why(&action) {
            if single {
                return Err(format!("change {} {why}", action.id));
            }
            answer.kept.push(Kept {
                change_id: action.id,
                kind: action.kind,
                why: why.to_owned(),
            });
            continue;
        }
        let what = one(connection, context, &action).await.map_err(|message| {
            format!(
                "change {} ({}) cannot be undone: {message}; nothing was undone",
                action.id, action.kind
            )
        })?;
        journal::mark_undone(
            connection,
            action.id,
            &params.reason,
            params.model_id.trim(),
        )
        .await
        .map_err(server("journal an undo"))?;
        answer.undone.push(Undone {
            change_id: action.id,
            kind: action.kind,
            what,
        });
    }
    if answer.undone.is_empty() {
        return Err(format!(
            "nothing in this batch can be undone{}",
            kept_list(&answer.kept)
        ));
    }
    Ok(answer)
}

/// Refuses no id or both, a missing reason or model id.
fn checked(params: &UndoParams) -> Result<(), String> {
    if params.change_id.is_some() == params.batch_id.is_some() {
        return Err("give `change_id` or `batch_id`, one of them".to_owned());
    }
    let reason = params.reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON {
        return Err(format!(
            "`reason` must say why, in 1 to {MAX_REASON} characters"
        ));
    }
    let model = params.model_id.trim();
    if model.is_empty() || model.chars().count() > MAX_MODEL_ID {
        return Err(format!(
            "`model_id` must be your model id, 1 to {MAX_MODEL_ID} characters"
        ));
    }
    Ok(())
}

/// Why `action` is left as it is, when it is.
fn kept_why(action: &Action) -> Option<&'static str> {
    if action.undone {
        Some("was undone already")
    } else if action.kind == "give_time" {
        Some("gave time, which cannot be undone: the minutes given stay")
    } else if matches!(
        action.kind.as_str(),
        "import_exam_draft" | "edit_exam_draft" | "compose_exam_draft"
    ) {
        Some(
            "made or changed a draft, which undo leaves as it is: edit the draft again, or the \
             teacher discards it in the app",
        )
    } else if action.kind == "import_listening_clues" {
        Some(
            "stored an exam's Listening clue times, which undo leaves as they are: call \
             `import_listening_clues` again to replace them",
        )
    } else if action.kind == "open_lesson" {
        Some(
            "opened a lesson room, which undo leaves open: the teacher ends it in the app, and \
             deletes an unused mock exam's test in Tests",
        )
    } else if action.kind == "set_test_times" && action.input["on_site"] == "stop" {
        Some("stopped a test, which cannot be undone: the work was handed in and marked")
    } else if action.kind == "free_student_name" {
        Some("freed a name, which cannot be undone: the old password is not kept")
    } else if action.kind == "unlock_student" {
        Some("lifted a login wait, which cannot be undone")
    } else {
        None
    }
}

/// `kept` as `: change 4 (give_time) ...; ...`.
fn kept_list(kept: &[Kept]) -> String {
    let each: Vec<String> = (kept.iter())
        .map(|kept| format!("change {} ({}) {}", kept.change_id, kept.kind, kept.why))
        .collect();
    format!(": {}", each.join("; "))
}

/// Undoes `action`; what it did.
async fn one(
    connection: &mut PgConnection,
    context: &Context,
    action: &Action,
) -> Result<String, String> {
    if matches!(action.kind.as_str(), "flag_student" | "withdraw_flag") {
        return flags::undo(connection, action).await;
    }
    if action.kind == "propose_key_answer" {
        return key::undo(connection, action).await;
    }
    if action.kind == "propose_explanation" {
        return explain::undo(connection, action).await;
    }
    let change: Change =
        serde_json::from_value(action.input.clone()).map_err(server("read a journalled change"))?;
    let (before, after): (&Value, &Value) = (&action.before, &action.after);
    match change {
        Change::SetMark(_) | Change::ClearMark(_) => {
            marks::undo(connection, context, &change, before, after).await
        }
        Change::ApproveFeedback(_) => feedback::undo(connection, &change, before, after).await,
        Change::SetTestStudents(_) | Change::SetGroupStudents(_) => {
            members::undo(connection, &change, before, after).await
        }
        Change::AddStudent(_) => accounts::undo(connection, &change, after).await,
        Change::CreateTest(_) => tests::undo(connection, context, after).await,
        Change::SetTestTimes(input) => times::undo(connection, input.test, before, after).await,
        Change::ResetAttempt(_) => attempts::undo(connection, &change, after).await,
        Change::GiveTime(_)
        | Change::OpenLesson(_)
        | Change::FreeStudentName(_)
        | Change::UnlockStudent(_) => Err(format!("{} cannot be undone", change.kind())),
    }
}
