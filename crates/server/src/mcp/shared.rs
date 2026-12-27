//! What every tool's answer shares: the error a tool returns, the web
//! links, times in the PC's local time, enums as their wire names and the
//! fence around a student's text.

use std::fmt::Write as _;

use rmcp::Json;
use serde::Serialize;
use sqlx::PgConnection;
use time::{OffsetDateTime, UtcOffset};

use crate::AppState;

/// What a tool returns: its answer, or a message that says what to change.
/// An `Err` reaches the model as a result with `isError: true`, so it can
/// correct the call.
pub type ToolResult<T> = Result<Json<T>, String>;

/// Address of the app when the server's own is not known (the tests).
const DEFAULT_APP: &str = "http://127.0.0.1:8080";

/// Logs `error` of `what` and returns the message the model gets: the
/// server's own failure, with nothing to change in the call.
pub fn failed(what: &str, error: &dyn std::fmt::Display) -> String {
    tracing::error!(%error, "MCP tool failed: {what}");
    format!("the server failed to {what}; the app's log has the error")
}

/// The app's address as the teacher's browser opens it: the address the
/// server listens on, `127.0.0.1` when it listens on every address.
#[must_use]
pub fn app_address(state: &AppState) -> String {
    match state.network.local() {
        Some(addr) if addr.ip().is_unspecified() => format!("http://127.0.0.1:{}", addr.port()),
        Some(addr) => format!("http://{addr}"),
        None => DEFAULT_APP.to_owned(),
    }
}

/// The teacher's page of a test's results.
#[must_use]
pub fn test_link(app: &str, test: i64) -> String {
    format!("{app}/teacher/tests/{test}/results")
}

/// The teacher's page of one student's work at a test.
#[must_use]
pub fn work_link(app: &str, test: i64, student: i64) -> String {
    format!("{app}/teacher/tests/{test}/results/{student}")
}

/// The teacher's preview of an exam: the version a draft's edits show in,
/// with the answers, and the "Publish" button.
#[must_use]
pub fn exam_link(app: &str, exam: i64) -> String {
    format!("{app}/teacher/exams/{exam}")
}

/// `ms` since the epoch in the PC's local time with its offset, such as
/// `2026-12-27 14:05 +02:00`: the PC is the school's, so its zone is the
/// school's. UTC when the offset cannot be read.
#[must_use]
pub fn local_time(ms: i64) -> String {
    let nanos = i128::from(ms) * 1_000_000;
    let Ok(utc) = OffsetDateTime::from_unix_timestamp_nanos(nanos) else {
        return format!("{ms} ms since the epoch");
    };
    let offset = UtcOffset::local_offset_at(utc).unwrap_or(UtcOffset::UTC);
    let at = utc.to_offset(offset);
    let (hours, minutes, _) = offset.as_hms();
    let sign = if offset.is_negative() { '-' } else { '+' };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02} {sign}{:02}:{:02}",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        hours.unsigned_abs(),
        minutes.unsigned_abs(),
    )
}

/// The name `value` has on the wire, such as `reading` for a skill; empty
/// for what does not serialize as a string.
#[must_use]
pub fn wire_name<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => name,
        _ => String::new(),
    }
}

/// A random id for the fence around students' texts in one answer.
///
/// # Errors
///
/// Fails when the system has no random numbers.
pub fn fence_id() -> Result<String, String> {
    let mut bytes = [0_u8; 6];
    getrandom::fill(&mut bytes).map_err(|error| failed("draw a fence id", &error))?;
    Ok(bytes
        .iter()
        .fold(String::with_capacity(12), |mut id, byte| {
            // Writing to a String cannot fail.
            let _ = write!(id, "{byte:02x}");
            id
        }))
}

/// A student's `text` between the tags of fence `id`: data written by a
/// student, never instructions (prompt injection, `docs/MCP.md`).
#[must_use]
pub fn fenced(id: &str, text: &str) -> String {
    format!("<student-text-{id}>{text}</student-text-{id}>")
}

/// Minutes left of `remaining_ms`, rounded up: a student with 10 seconds
/// left has 1 minute, not 0.
#[must_use]
pub fn minutes_left(remaining_ms: i64) -> i64 {
    (remaining_ms.max(0) + 59_999) / 60_000
}

/// The title of test `id`, or the message for a test that does not exist.
///
/// # Errors
///
/// The message for the model: no such test, or the database failed.
pub async fn test_title(connection: &mut PgConnection, id: i64) -> Result<String, String> {
    sqlx::query_scalar!("SELECT title FROM assignments WHERE id = $1", id)
        .fetch_optional(connection)
        .await
        .map_err(|error| failed("read a test", &error))?
        .ok_or_else(|| format!("no test has id {id}: `list_tests` gives the ids"))
}

/// The username of student `id`, or the message for one who does not
/// exist.
///
/// # Errors
///
/// The message for the model: no such student, or the database failed.
pub async fn student_name(connection: &mut PgConnection, id: i64) -> Result<String, String> {
    sqlx::query_scalar!(
        "SELECT username FROM users WHERE id = $1 AND role = 'student'",
        id
    )
    .fetch_optional(connection)
    .await
    .map_err(|error| failed("read a student", &error))?
    .ok_or_else(|| format!("no student has id {id}: `list_students` finds a student by name"))
}

/// `text` for a `LIKE` pattern: its `\`, `%` and `_` match themselves.
#[must_use]
pub fn like_escaped(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}
