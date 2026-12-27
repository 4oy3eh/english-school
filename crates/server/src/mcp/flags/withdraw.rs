//! `withdraw_flag`: a current flag taken back with a reason, kept in the
//! table and the journal; and the undo of both flag tools for
//! `undo_action`.

use rmcp::Json;
use serde_json::{Value, json};
use sqlx::PgConnection;

use super::{WithdrawAnswer, WithdrawParams};
use crate::{
    AppState,
    ai::jobs::MAX_MODEL_ID,
    exams::content::from_text,
    integrity::reviews::{Sign, current_flags},
    mcp::{
        changes::{
            MAX_REASON,
            journal::{self, Action, Entry},
            outcome::{Outcome, server},
        },
        shared::{ToolResult, app_address, failed, work_link},
    },
};

/// The flag a withdrawal names, as stored.
struct Stored {
    /// Its sign.
    sign: Sign,
    /// Its attempt.
    attempt: i64,
    /// The attempt's test.
    test: i64,
    /// The attempt's student.
    student: i64,
    /// The student's name.
    name: String,
}

/// Withdraws the flag of `params` and journals it.
///
/// # Errors
///
/// The message for the model: no such flag, one withdrawn already or no
/// longer current, or the server's failure. Nothing changed then.
pub async fn run(state: &AppState, params: WithdrawParams) -> ToolResult<WithdrawAnswer> {
    checked(&params)?;
    let mut transaction = (state.pool.begin().await).map_err(server("start a withdrawal"))?;
    let flag = params.flag_id;
    let stored = current(&mut transaction, flag).await?;
    sqlx::query!(
        "UPDATE review_flags
         SET withdrawn_at = now(), withdraw_reason = $2, withdraw_model_id = $3
         WHERE id = $1",
        flag,
        params.reason.trim(),
        params.model_id.trim()
    )
    .execute(&mut *transaction)
    .await
    .map_err(server("withdraw a flag"))?;
    let link = work_link(&app_address(state), stored.test, stored.student);
    let outcome = Outcome::new(
        format!("{}: flag {flag} withdrawn", stored.name),
        Some(link.clone()),
        json!({ "flag": flag, "withdrawn": false }),
        json!({ "flag": flag, "withdrawn": true }),
    );
    let change_id = journalled(&mut transaction, &params, &outcome).await?;
    transaction
        .commit()
        .await
        .map_err(server("commit a withdrawal"))?;
    tracing::info!(flag, attempt = stored.attempt, model = %params.model_id, "MCP flag withdrawn");
    Ok(Json(WithdrawAnswer {
        change_id,
        flag_id: flag,
        sign: stored.sign,
        student: stored.name,
        link,
    }))
}

/// Refuses a missing model id or reason.
fn checked(params: &WithdrawParams) -> Result<(), String> {
    let model = params.model_id.trim();
    if model.is_empty() || model.chars().count() > MAX_MODEL_ID {
        return Err(format!(
            "`model_id` must be your model id, 1 to {MAX_MODEL_ID} characters"
        ));
    }
    let reason = params.reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON {
        return Err(format!(
            "`reason` must say why, in 1 to {MAX_REASON} characters"
        ));
    }
    Ok(())
}

/// Flag `flag` with its row held, once checked it is current.
async fn current(connection: &mut PgConnection, flag: i64) -> Result<Stored, String> {
    let row = sqlx::query!(
        r#"SELECT f.sign, r.attempt_id, a.assignment_id, a.student_id, u.username,
                  f.withdrawn_at IS NOT NULL AS "withdrawn!"
           FROM review_flags f
           JOIN integrity_reviews r ON r.id = f.review_id
           JOIN exam_attempts a ON a.id = r.attempt_id
           JOIN users u ON u.id = a.student_id
           WHERE f.id = $1
           FOR UPDATE OF f"#,
        flag
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(server("read a flag"))?
    .ok_or_else(|| format!("no flag has id {flag}"))?;
    if row.withdrawn {
        return Err(format!("flag {flag} was withdrawn already"));
    }
    let flags = (current_flags(connection, Some(row.attempt_id), None).await)
        .map_err(|error| failed("read the current flags", &*error))?;
    if !(flags.get(&row.attempt_id).into_iter().flatten()).any(|one| one.id == flag) {
        return Err(format!(
            "flag {flag} is no longer current: a later review replaced it, or its review was \
             undone; `test_status` lists the current flags"
        ));
    }
    Ok(Stored {
        sign: from_text(&row.sign).map_err(server("read a sign"))?,
        attempt: row.attempt_id,
        test: row.assignment_id,
        student: row.student_id,
        name: row.username,
    })
}

/// Journals the withdrawal as a batch of one change; the change's id.
async fn journalled(
    connection: &mut PgConnection,
    params: &WithdrawParams,
    outcome: &Outcome,
) -> Result<i64, String> {
    let batch = journal::new_batch(connection, params.model_id.trim())
        .await
        .map_err(server("journal a withdrawal"))?;
    let input = serde_json::to_value(params).map_err(server("journal a withdrawal"))?;
    let entry = Entry {
        batch,
        position: 0,
        kind: "withdraw_flag",
        input: &input,
        reason: &params.reason,
        outcome,
    };
    journal::record(connection, entry)
        .await
        .map_err(server("journal a withdrawal"))
}

/// Undoes a journalled `flag_student` (the review is marked undone, so the
/// flags it replaced are current again) or `withdraw_flag` (the flag is
/// back); what it did.
///
/// # Errors
///
/// The message: the review or the withdrawal was undone already, or the
/// server's failure.
pub async fn undo(connection: &mut PgConnection, action: &Action) -> Result<String, String> {
    let id = |key: &str| {
        (action.after.get(key).and_then(Value::as_i64))
            .ok_or_else(|| failed("read a journalled flag", &format!("no `{key}` in `after`")))
    };
    if action.kind == "flag_student" {
        let review = id("review")?;
        let done = sqlx::query!(
            "UPDATE integrity_reviews SET undone_at = now() WHERE id = $1 AND undone_at IS NULL",
            review
        )
        .execute(connection)
        .await
        .map_err(server("undo a review"))?;
        return if done.rows_affected() == 1 {
            Ok(format!(
                "review {review} undone: its flags are gone and those it replaced are back"
            ))
        } else {
            Err(format!("review {review} was undone already"))
        };
    }
    let flag = id("flag")?;
    let done = sqlx::query!(
        "UPDATE review_flags SET withdrawn_at = NULL, withdraw_reason = NULL,
             withdraw_model_id = NULL
         WHERE id = $1 AND withdrawn_at IS NOT NULL",
        flag
    )
    .execute(connection)
    .await
    .map_err(server("undo a withdrawal"))?;
    if done.rows_affected() == 1 {
        Ok(format!("flag {flag} is back"))
    } else {
        Err(format!("flag {flag} is not withdrawn"))
    }
}
