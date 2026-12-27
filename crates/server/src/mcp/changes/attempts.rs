//! `reset_attempt` and its undo: the teacher's reset (`attempts::reset`),
//! made as Claude Code's account. The old attempt is never deleted, only
//! marked replaced; the undo makes it current again while the student has
//! not started a new one.

use serde_json::{Value, json};
use sqlx::PgConnection;

use super::{
    Change, WorkOf,
    outcome::{Context, Outcome, checked_name, server},
};
use crate::{
    attempts::reset::{Replaced, Reset, Restore, reset_in, restore_in},
    mcp::shared::{local_time, test_title, work_link},
};

/// Makes `reset_attempt`.
///
/// # Errors
///
/// The message for the model: a wrong name, no such test, a student who
/// has not started, a test the student could not start again now, a mock
/// exam whose answers are shown, or the server's failure.
pub async fn reset(
    connection: &mut PgConnection,
    context: &Context,
    work: &WorkOf,
) -> Result<Outcome, String> {
    let name = checked_name(connection, &work.who).await?;
    test_title(connection, work.test).await?;
    // A new attempt would be answered with the right answers on screen.
    if (context.lessons.of_test(work.test)).is_some_and(|room| room.has_checked()) {
        return Err("the test's mock exam is being checked together: its answers are shown".into());
    }
    let reset = reset_in(connection, work.test, work.who.student, context.assistant)
        .await
        .map_err(server("reset an attempt"))?;
    let replaced = match reset {
        Reset::NotStarted => return Err("the student has not started this test".into()),
        Reset::Closed => {
            return Err(
                "the student could not start again now: the test's window is not \
                        open, it was stopped, the student's time from its start is over, or \
                        its exam is not published; reopen the test first"
                    .into(),
            );
        }
        Reset::Replaced(replaced) => replaced,
    };
    let what = described(&name, &replaced);
    let link = work_link(&context.app, work.test, work.who.student);
    let mut outcome = Outcome::new(
        what,
        Some(link),
        json!({ "attempt": replaced.attempt, "replaced": false }),
        json!({ "attempt": replaced.attempt, "replaced": true }),
    );
    outcome.test_changed = Some(work.test);
    Ok(outcome)
}

/// What a reset of `name`'s attempt did, in words.
fn described(name: &str, replaced: &Replaced) -> String {
    format!(
        "{name}: attempt {} (started {}, {} questions answered) is kept as replaced; the \
         student starts a new empty attempt from their list of tests, and `student_work` \
         with `attempt` reads the old one",
        replaced.attempt,
        local_time(replaced.started_ms),
        replaced.answers
    )
}

/// Makes the attempt a reset replaced current again, while the student
/// has not started a new one; what it did.
///
/// # Errors
///
/// The message for the model: the student started again since, or the
/// server's failure.
pub async fn undo(
    connection: &mut PgConnection,
    change: &Change,
    after: &Value,
) -> Result<String, String> {
    let Change::ResetAttempt(work) = change else {
        return Err("not a reset".to_owned());
    };
    let attempt = after["attempt"].as_i64().unwrap_or_default();
    let restore = restore_in(connection, attempt)
        .await
        .map_err(server("put an attempt back"))?;
    match restore {
        Restore::Restored => Ok(format!(
            "student {}: attempt {attempt} is current again",
            work.who.student
        )),
        Restore::StartedAgain(newer) => Err(format!(
            "the student started a new attempt since ({newer}): it would be lost from view"
        )),
        Restore::NotReplaced => Err(format!("attempt {attempt} is not replaced")),
    }
}
