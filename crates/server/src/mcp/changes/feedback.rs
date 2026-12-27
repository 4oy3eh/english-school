//! `approve_feedback` and its undo: the teacher's approval of the feedback
//! for the report (`results::feedback`), made as Claude Code's account.
//! The value kept for the undo is the approval before, whole.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgConnection;

use super::{
    ApproveFeedback, Change,
    outcome::{Context, Outcome, checked_name, journalled_attempt, server},
};
use crate::{
    mcp::shared::work_link,
    results::{feedback::approve_in, feedback_prompt::Feedback, work::attempt_of},
};

/// Makes `approve_feedback`.
///
/// # Errors
///
/// The message for the model: a wrong name, feedback not in its shape or
/// not on the AI's current text, or the server's failure.
pub async fn approve(
    connection: &mut PgConnection,
    context: &Context,
    input: &ApproveFeedback,
) -> Result<Outcome, String> {
    let work = &input.work;
    let name = checked_name(connection, &work.who).await?;
    let feedback: Feedback = serde_json::from_value(input.feedback.clone()).map_err(|error| {
        format!(
            "`feedback` is not {{\"skills\": [{{\"skill\", \"strengths\", \"weaknesses\"}}], \
             \"summary\"}}: {error}"
        )
    })?;
    let attempt = attempt_of(connection, work.test, work.who.student)
        .await
        .map_err(server("read an attempt"))?
        .ok_or_else(|| "the student has not started this test".to_owned())?;
    let before = approval(connection, attempt).await?;
    let approved = approve_in(
        connection,
        (work.test, work.who.student),
        context.assistant,
        feedback,
    )
    .await
    .map_err(server("approve feedback"))?;
    approved.map_err(refused)?;
    let mut after = approval(connection, attempt).await?;
    // The undo checks the attempt is still this one (a reset since).
    after["attempt"] = attempt.into();
    let link = work_link(&context.app, work.test, work.who.student);
    let what = format!("{name}: feedback approved for the report");
    Ok(Outcome::new(what, Some(link), before, after))
}

/// What the refusal `status` of an approval means for the model.
fn refused(status: StatusCode) -> String {
    match status {
        StatusCode::NOT_FOUND => "the student has not started this test".to_owned(),
        StatusCode::CONFLICT => "the work is not marked now: the student answers again or its \
                                 marks are coming; try later"
            .to_owned(),
        _ => "no finished text of the AI on the work as it is now (a mark changed since: finish \
              its `attempt.feedback` job first), or the feedback is not on the work's skills, \
              each once in order, within the limits"
            .to_owned(),
    }
}

/// The approval of `attempt` as the journal keeps it: `approved` is null
/// when there is none.
async fn approval(connection: &mut PgConnection, attempt: i64) -> Result<Value, String> {
    let row = sqlx::query!(
        r#"SELECT feedback, job_id, teacher_id,
                  (extract(epoch FROM approved_at) * 1000)::bigint AS "approved_ms!"
           FROM feedback_approvals WHERE attempt_id = $1"#,
        attempt
    )
    .fetch_optional(connection)
    .await
    .map_err(server("read an approval"))?;
    Ok(row.map_or_else(
        || json!({ "approved": null }),
        |row| {
            json!({
                "approved": row.feedback,
                "job_id": row.job_id,
                "teacher_id": row.teacher_id,
                "approved_ms": row.approved_ms,
            })
        },
    ))
}

/// Puts the approval of `approve_feedback` `change` back to `before`,
/// while it is still `after`; what it did.
///
/// # Errors
///
/// The message for the model: changed since, or the server's failure.
pub async fn undo(
    connection: &mut PgConnection,
    change: &Change,
    before: &Value,
    after: &Value,
) -> Result<String, String> {
    let Change::ApproveFeedback(input) = change else {
        return Err("not a feedback approval".to_owned());
    };
    let work = &input.work;
    let attempt = journalled_attempt(connection, work, after).await?;
    let now = approval(connection, attempt).await?;
    if now["approved"] != after["approved"] || now["job_id"] != after["job_id"] {
        return Err("the feedback was approved again since".to_owned());
    }
    restore(connection, attempt, before).await?;
    Ok(format!(
        "student {}: the feedback approved before is back",
        work.who.student
    ))
}

/// Writes approval `before` of `attempt` back, or deletes the approval
/// when there was none.
async fn restore(
    connection: &mut PgConnection,
    attempt: i64,
    before: &Value,
) -> Result<(), String> {
    let query = if before["approved"].is_null() {
        sqlx::query!(
            "DELETE FROM feedback_approvals WHERE attempt_id = $1",
            attempt
        )
    } else {
        sqlx::query!(
            "UPDATE feedback_approvals
             SET feedback = $2, job_id = $3, teacher_id = $4,
                 approved_at = to_timestamp($5::bigint / 1000.0)
             WHERE attempt_id = $1",
            attempt,
            before["approved"],
            before["job_id"].as_i64(),
            before["teacher_id"].as_i64(),
            before["approved_ms"].as_i64()
        )
    };
    query
        .execute(connection)
        .await
        .map_err(server("restore an approval"))?;
    Ok(())
}
