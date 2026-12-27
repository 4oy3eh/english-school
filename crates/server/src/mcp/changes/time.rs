//! `give_time`: the teacher's "Give time" (`attempts::teacher`), made as
//! Claude Code's account, at most [`MAX_MINUTES`] a change. The time's
//! ledger is never rewritten, so it cannot be undone (owner, 2026-12-27).

use serde_json::json;
use sqlx::PgConnection;

use super::{
    GiveTime,
    outcome::{Context, Outcome, checked_name, server},
};
use crate::{
    attempts::{ledger::Change, teacher::grant_in, time::AttemptTime},
    mcp::shared::{minutes_left, work_link},
};

/// The most minutes one change gives (`docs/MCP.md`, "Dangers").
pub const MAX_MINUTES: u16 = 60;

/// Makes `give_time`.
///
/// # Errors
///
/// The message for the model: a wrong name, minutes out of range, a mock
/// exam whose answers are shown, a student who has not started, or the
/// server's failure.
pub async fn give(
    connection: &mut PgConnection,
    context: &Context,
    input: &GiveTime,
) -> Result<Outcome, String> {
    let work = &input.work;
    if input.minutes == 0 || input.minutes > MAX_MINUTES {
        return Err(format!("`minutes` is 1 to {MAX_MINUTES}"));
    }
    let name = checked_name(connection, &work.who).await?;
    // More minutes would reopen the attempt while the right answers are on
    // the class's screens.
    if (context.lessons.of_test(work.test)).is_some_and(|room| room.has_checked()) {
        return Err("the test's mock exam is being checked together: its answers are shown".into());
    }
    let change = Change::Grant {
        by: context.assistant,
        minutes: input.minutes,
    };
    let time = grant_in(connection, work.test, work.who.student, change)
        .await
        .map_err(server("give time"))?
        .ok_or_else(|| "the student has not started this test".to_owned())?;
    let now = match time {
        AttemptTime::Running { remaining_ms, .. } => {
            format!("{} minutes left now", minutes_left(remaining_ms))
        }
        AttemptTime::Waiting { minutes } => {
            format!("{minutes} minutes wait for the student to press \"Start\"")
        }
        AttemptTime::Finished { .. } => "the attempt is finished".to_owned(),
    };
    let what = format!("{name}: {} minutes given, {now}", input.minutes);
    let link = work_link(&context.app, work.test, work.who.student);
    let mut outcome = Outcome::new(
        what,
        Some(link),
        json!({}),
        json!({ "minutes_given": input.minutes, "now": now }),
    );
    outcome.undoable = false;
    outcome.test_changed = Some(work.test);
    Ok(outcome)
}
