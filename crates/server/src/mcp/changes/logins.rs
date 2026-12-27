//! `free_student_name` and `unlock_student`: the teacher's "free the name"
//! and "lift the wait" (`students::accounts`), made as Claude Code's
//! account. No password passes through Claude: freeing a name only drops
//! it, and the student picks a new one from a test's list. Neither is
//! undone: the old password is not kept anywhere Claude reads, and the
//! failed logins live in memory.

use std::time::Instant;

use serde_json::json;
use sqlx::PgConnection;

use super::{
    Named,
    outcome::{AfterCommit, Context, Outcome, checked_name, server},
};
use crate::auth;

/// Makes `free_student_name`.
///
/// # Errors
///
/// The message for the model: a wrong name, or the server's failure.
pub async fn free(connection: &mut PgConnection, who: &Named) -> Result<Outcome, String> {
    let name = checked_name(connection, who).await?;
    let had_password = sqlx::query_scalar!(
        r#"SELECT password_hash IS NOT NULL AS "had!" FROM users WHERE id = $1"#,
        who.student
    )
    .fetch_one(&mut *connection)
    .await
    .map_err(server("read an account"))?;
    auth::free_student_name(&mut *connection, who.student)
        .await
        .map_err(server("free a name"))?;
    let what = if had_password {
        format!(
            "{name}: the password is gone and their sessions end; they pick the name again on \
             a test's link and set a new password"
        )
    } else {
        format!("{name} had no password: the name was free already")
    };
    let mut outcome = Outcome::new(
        what,
        None,
        json!({ "password": had_password }),
        json!({ "password": false }),
    );
    outcome.undoable = false;
    outcome.after_commit = Some(AfterCommit::ClearLogin(name));
    Ok(outcome)
}

/// Makes `unlock_student`: the wait is lifted once the batch is committed.
///
/// # Errors
///
/// The message for the model: a wrong name, or the server's failure.
pub async fn unlock(
    connection: &mut PgConnection,
    context: &Context,
    who: &Named,
) -> Result<Outcome, String> {
    let name = checked_name(connection, who).await?;
    let locked = (context.logins.wait_left(&name, Instant::now())).is_some();
    let what = if locked {
        format!("{name} may log in now: the wait after failed logins is lifted")
    } else {
        format!("{name} was not waiting: their failed logins are forgotten")
    };
    let mut outcome = Outcome::new(
        what,
        None,
        json!({ "locked": locked }),
        json!({ "locked": false }),
    );
    outcome.undoable = false;
    outcome.after_commit = Some(AfterCommit::ClearLogin(name));
    Ok(outcome)
}
