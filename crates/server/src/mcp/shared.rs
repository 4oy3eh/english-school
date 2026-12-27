//! What every tool's answer shares: the error a tool returns, the web
//! links, times in the PC's local time, enums as their wire names and the
//! fence around a student's text.

use std::fmt::Write as _;

use rmcp::Json;
use serde::Serialize;
use sqlx::PgConnection;
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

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

/// What a time given to a tool must look like, for the messages.
pub const TIME_FORMAT: &str = "`now`, or `YYYY-MM-DD HH:MM` in the school's local time, \
                               optionally with an offset such as `+02:00`";

/// A time given to a tool: `now`, or `YYYY-MM-DD HH:MM` (a `T` between
/// them allowed) in the PC's local time, the school's, optionally followed
/// by an offset (`+02:00`, `-05:00`, `Z`). In UTC, to the second.
///
/// # Errors
///
/// The message for the model when the text is not such a time.
pub fn parse_local(text: &str) -> Result<OffsetDateTime, String> {
    let text = text.trim();
    let wrong = || format!("{text:?} is not a time: give {TIME_FORMAT}");
    if text.eq_ignore_ascii_case("now") {
        let now = OffsetDateTime::now_utc();
        return now.replace_nanosecond(0).map_err(|_| wrong());
    }
    let text_t = text.replacen('T', " ", 1);
    let mut parts = text_t.split_whitespace();
    let (Some(day), Some(clock)) = (parts.next(), parts.next()) else {
        return Err(wrong());
    };
    let (clock, attached) = split_offset(clock);
    let offset = match (attached, parts.next(), parts.next()) {
        (Some(offset), None, None) | (None, Some(offset), None) => {
            Some(parse_offset(offset).ok_or_else(wrong)?)
        }
        (None, None, None) => None,
        _ => return Err(wrong()),
    };
    let at = PrimitiveDateTime::new(
        parse_day(day).ok_or_else(wrong)?,
        parse_clock(clock).ok_or_else(wrong)?,
    );
    Ok(offset.map_or_else(
        || local_at(at),
        |offset| at.assume_offset(offset).to_offset(UtcOffset::UTC),
    ))
}

/// `clock` without an offset written onto it (`09:00+02:00`, `09:00Z`),
/// and that offset.
fn split_offset(clock: &str) -> (&str, Option<&str>) {
    if let Some(stripped) = clock.strip_suffix(['Z', 'z']) {
        return (stripped, Some("Z"));
    }
    match clock.find(['+', '-']) {
        Some(at) => (&clock[..at], Some(&clock[at..])),
        None => (clock, None),
    }
}

/// `YYYY-MM-DD`.
fn parse_day(day: &str) -> Option<Date> {
    let mut numbers = day.split('-');
    let year = numbers.next()?.parse().ok()?;
    let month: u8 = numbers.next()?.parse().ok()?;
    let date = numbers.next()?.parse().ok()?;
    if numbers.next().is_some() {
        return None;
    }
    Date::from_calendar_date(year, Month::try_from(month).ok()?, date).ok()
}

/// `HH:MM`, or `HH:MM:SS`.
fn parse_clock(clock: &str) -> Option<Time> {
    let mut numbers = clock.split(':');
    let hour = numbers.next()?.parse().ok()?;
    let minute = numbers.next()?.parse().ok()?;
    let second = numbers
        .next()
        .map_or(Some(0), |second| second.parse().ok())?;
    if numbers.next().is_some() {
        return None;
    }
    Time::from_hms(hour, minute, second).ok()
}

/// `+HH:MM`, `-HH:MM`, `Z` or `UTC`.
fn parse_offset(offset: &str) -> Option<UtcOffset> {
    if offset.eq_ignore_ascii_case("z") || offset.eq_ignore_ascii_case("utc") {
        return Some(UtcOffset::UTC);
    }
    let (sign, rest) = match offset.split_at_checked(1)? {
        ("+", rest) => (1, rest),
        ("-", rest) => (-1, rest),
        _ => return None,
    };
    let (hours, minutes) = rest.split_once(':').unwrap_or((rest, "0"));
    let hours: i8 = hours.parse().ok()?;
    let minutes: i8 = minutes.parse().ok()?;
    UtcOffset::from_hms(sign * hours, sign * minutes, 0).ok()
}

/// `at` read in the PC's local time; UTC when its offset is not known.
fn local_at(at: PrimitiveDateTime) -> OffsetDateTime {
    let offset_of =
        |moment: OffsetDateTime| UtcOffset::local_offset_at(moment).unwrap_or(UtcOffset::UTC);
    let guess = at.assume_offset(offset_of(at.assume_utc()));
    // Near a change of the clock the offset of the guess is the right one.
    at.assume_offset(offset_of(guess)).to_offset(UtcOffset::UTC)
}

/// Milliseconds since the epoch of `at`.
#[must_use]
pub fn epoch_ms(at: OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

/// `at` as RFC 3339 in UTC, such as `2026-12-28T07:00:00Z`, as the test
/// routes take it.
#[must_use]
pub fn rfc3339_utc(at: OffsetDateTime) -> String {
    let at = at.to_offset(UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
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

#[cfg(test)]
mod tests {
    use super::{parse_local, rfc3339_utc};

    #[test]
    fn a_time_with_an_offset_is_read_in_utc() -> Result<(), String> {
        let at = |text: &str| parse_local(text).map(rfc3339_utc);
        assert_eq!(at("2026-12-28 09:00 +02:00")?, "2026-12-28T07:00:00Z");
        assert_eq!(at("2026-12-28T09:00+02:00")?, "2026-12-28T07:00:00Z");
        assert_eq!(at("2026-12-28T09:00:30Z")?, "2026-12-28T09:00:30Z");
        assert_eq!(at("2026-12-28 09:00 -05:30")?, "2026-12-28T14:30:00Z");
        Ok(())
    }

    #[test]
    fn what_is_not_a_time_is_refused() {
        for text in [
            "tomorrow",
            "2026-12-28",
            "2026-13-01 09:00",
            "2026-12-28 25:00",
            "09:00",
        ] {
            let message = parse_local(text).err().unwrap_or_default();
            assert!(message.contains("is not a time"), "{text}: {message}");
        }
    }

    #[test]
    fn now_and_a_local_time_are_read() {
        assert!(parse_local(" NOW ").is_ok());
        assert!(parse_local("2026-12-28 09:00").is_ok());
    }
}
