//! What the changes share: who makes them, the check of a student's name,
//! what a change returns and the messages of a failure.

use std::{fmt::Display, sync::Arc};

use serde_json::Value;
use sqlx::PgConnection;

use super::{Named, WorkOf};
use crate::{
    lessons::{Rooms, room::RoomSetup},
    mcp::shared::{failed, student_name},
    results::work::attempt_of,
    throttle::LoginThrottle,
};

/// What a change runs with.
#[derive(Debug, Clone)]
pub struct Context {
    /// The app's address, for the links.
    pub app: String,
    /// Claude Code's own account, which the changes are made as.
    pub assistant: i64,
    /// The open lesson rooms.
    pub lessons: Arc<Rooms>,
    /// The failed logins of each username.
    pub logins: Arc<LoginThrottle>,
}

/// What a change did, before it is journalled.
#[derive(Debug)]
pub struct Outcome {
    /// What it did, in words.
    pub what: String,
    /// The teacher's page of the work or the test.
    pub link: Option<String>,
    /// The values before, for the undo.
    pub before: Value,
    /// The values after: the undo is refused once they are not.
    pub after: Value,
    /// Existing students with a similar name (`add_student`).
    pub similar_names: Vec<String>,
    /// `undo_action` can put `before` back.
    pub undoable: bool,
    /// A test whose lesson room is told once committed.
    pub test_changed: Option<i64>,
    /// What the app's memory does once committed: never in a batch only
    /// checked.
    pub after_commit: Option<AfterCommit>,
}

/// What a change does in the app's memory once its batch is committed.
#[derive(Debug)]
pub enum AfterCommit {
    /// The lesson room of this test is told the test stopped.
    TestStopped(i64),
    /// A lesson room opens.
    OpenRoom(Box<RoomSetup>),
    /// The failed logins of this username are forgotten.
    ClearLogin(String),
}

impl Outcome {
    /// An undoable outcome with no similar names and no lesson to tell.
    #[must_use]
    pub fn new(what: String, link: Option<String>, before: Value, after: Value) -> Self {
        Self {
            what,
            link,
            before,
            after,
            similar_names: Vec::new(),
            undoable: true,
            test_changed: None,
            after_commit: None,
        }
    }
}

/// The message of the server's failure to `what`, logged.
pub fn server<E: Display>(what: &'static str) -> impl FnOnce(E) -> String {
    move |error| failed(what, &error)
}

/// The id of Claude Code's own account, made by the migration.
///
/// # Errors
///
/// The message for the model when it is missing or the database failed.
pub async fn assistant(connection: &mut PgConnection) -> Result<i64, String> {
    sqlx::query_scalar!("SELECT id FROM users WHERE role = 'assistant'")
        .fetch_optional(connection)
        .await
        .map_err(server("read Claude Code's account"))?
        .ok_or_else(|| {
            failed(
                "find Claude Code's account",
                &"no user has role 'assistant'",
            )
        })
}

/// The name of `who`, after checking it is the name expected.
///
/// # Errors
///
/// No such student, another name (both are given), or the database
/// failed.
pub async fn checked_name(connection: &mut PgConnection, who: &Named) -> Result<String, String> {
    let name = student_name(connection, who.student).await?;
    if name.trim().to_lowercase() == who.expect_name.trim().to_lowercase() {
        Ok(name)
    } else {
        Err(format!(
            "student {} is {name:?}, not {:?}: check the id with `list_students`",
            who.student, who.expect_name
        ))
    }
}

/// The current attempt of `work`, which a change journalled with `after`
/// was made on: refused when a reset replaced that attempt since, so an
/// undo never lands on the new one. A change journalled before resets
/// existed names no attempt: refused when the student has a replaced one.
///
/// # Errors
///
/// The message for the model: reset since, not started, or the server's
/// failure.
pub async fn journalled_attempt(
    connection: &mut PgConnection,
    work: &WorkOf,
    after: &Value,
) -> Result<i64, String> {
    let current = attempt_of(connection, work.test, work.who.student)
        .await
        .map_err(server("read an attempt"))?;
    let reset_since = match after["attempt"].as_i64() {
        Some(journalled) => current != Some(journalled),
        None => sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM exam_attempts
                              WHERE assignment_id = $1 AND student_id = $2
                                AND replaced_at IS NOT NULL) AS "reset!""#,
            work.test,
            work.who.student
        )
        .fetch_one(&mut *connection)
        .await
        .map_err(server("read an attempt"))?,
    };
    if reset_since {
        return Err("the student's attempt was reset since: the change was on the old one".into());
    }
    current.ok_or_else(|| "the student's attempt is gone".to_owned())
}
