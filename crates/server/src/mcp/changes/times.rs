//! `set_test_times` and its undo. A test in a window gets new open and
//! close times through the teacher's own save (`assignments::set_window_in`);
//! an on-site test starts now (`assignments::start_in`) or stops
//! (`attempts::stop_in`, which hands in every attempt still running). Times
//! go in and come back in the school's local time with its offset, and the
//! batch says how many students are writing now (`docs/MCP.md`, "Dangers").
//!
//! The undo puts a window's times back while they are still the ones set,
//! and a start back while nobody joined; a stop is never undone.

use serde_json::{Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::{
    OnSiteAction, SetTestTimes,
    outcome::{AfterCommit, Context, Outcome, server},
    tests::checked_window,
};
use crate::{
    assignments::{Saved, set_window_in, start_in},
    attempts::{
        ledger::{Attempts, times},
        stop_in,
        time::Time,
    },
    mcp::shared::{epoch_ms, failed, local_time, parse_local, rfc3339_utc, test_link},
};

/// A test's times as stored, in milliseconds since the epoch.
struct Stored {
    /// Its title.
    title: String,
    /// `window` or `on_site`.
    kind: String,
    /// When a window opens.
    opens_ms: Option<i64>,
    /// When a window closes.
    closes_ms: Option<i64>,
    /// When an on-site test starts.
    starts_ms: Option<i64>,
}

/// Makes `set_test_times`.
///
/// # Errors
///
/// The message for the model: no such test, times that do not fit its
/// kind, a wrong or past time, a start or stop that does not apply, or the
/// server's failure.
pub async fn set(
    connection: &mut PgConnection,
    context: &Context,
    input: &SetTestTimes,
) -> Result<Outcome, String> {
    let stored = stored(connection, input.test).await?;
    let window_given = input.opens.is_some() || input.closes.is_some();
    let mut outcome = match (stored.kind.as_str(), input.on_site, window_given) {
        ("window", None, true) => window(connection, input, &stored).await?,
        ("on_site", Some(OnSiteAction::StartNow), false) => {
            start_now(connection, input.test, &stored).await?
        }
        ("on_site", Some(OnSiteAction::Stop), false) => {
            stop(connection, input.test, &stored).await?
        }
        ("window", _, _) => {
            return Err(format!(
                "test {} is in a window: give `opens`, `closes` or both, and no `on_site`",
                input.test
            ));
        }
        _ => {
            return Err(format!(
                "test {} is on site: give `on_site` (`start_now` or `stop`), and no `opens` or \
                 `closes`",
                input.test
            ));
        }
    };
    outcome.link = Some(test_link(&context.app, input.test));
    outcome.test_changed = Some(input.test);
    Ok(outcome)
}

/// Test `id`'s times, its row locked.
async fn stored(connection: &mut PgConnection, id: i64) -> Result<Stored, String> {
    sqlx::query_as!(
        Stored,
        r#"SELECT title, kind,
                  (extract(epoch FROM opens_at) * 1000)::bigint AS opens_ms,
                  (extract(epoch FROM closes_at) * 1000)::bigint AS closes_ms,
                  (extract(epoch FROM starts_at) * 1000)::bigint AS starts_ms
           FROM assignments WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(connection)
    .await
    .map_err(server("read a test"))?
    .ok_or_else(|| format!("no test has id {id}: `list_tests` gives the ids"))
}

/// `ms` since the epoch as a time.
fn moment(ms: i64) -> Result<OffsetDateTime, String> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .map_err(|error| failed("read a test's time", &error))
}

/// `ms` in local time, or `null`.
fn shown(ms: Option<i64>) -> Value {
    ms.map_or(Value::Null, |ms| Value::String(local_time(ms)))
}

/// `ms` in local time, or "none".
fn shown_text(ms: Option<i64>) -> String {
    ms.map_or_else(|| "none".to_owned(), local_time)
}

/// The time `given`, or the stored `ms` when none is given; a close in
/// the past is refused unless it is `now`.
fn new_time(
    given: Option<&String>,
    ms: Option<i64>,
    is_close: bool,
) -> Result<OffsetDateTime, String> {
    let Some(text) = given else {
        return moment(ms.unwrap_or_default());
    };
    let at = parse_local(text)?;
    let now = OffsetDateTime::now_utc();
    if is_close && !text.trim().eq_ignore_ascii_case("now") && at <= now {
        return Err(format!(
            "`closes` {} is past: give `now` to close the test at once",
            local_time(epoch_ms(at))
        ));
    }
    Ok(at)
}

/// New open and close times of a test in a window.
async fn window(
    connection: &mut PgConnection,
    input: &SetTestTimes,
    stored: &Stored,
) -> Result<Outcome, String> {
    let opens = new_time(input.opens.as_ref(), stored.opens_ms, false)?;
    let closes = new_time(input.closes.as_ref(), stored.closes_ms, true)?;
    checked_window(opens, closes)?;
    let writing = writing_now(connection, input.test).await?;
    let saved = set_window_in(
        connection,
        input.test,
        &rfc3339_utc(opens),
        &rfc3339_utc(closes),
    )
    .await
    .map_err(|error| failed("set a test's times", &*error))?;
    if saved != Saved::Assignment(input.test) {
        return Err(format!("the app refused the times ({saved:?})"));
    }
    let (opens_ms, closes_ms) = (epoch_ms(opens), epoch_ms(closes));
    let earlier = stored.closes_ms.is_some_and(|old| closes_ms < old);
    let cut = if earlier && writing > 0 {
        format!(
            "; {writing} students are writing now: their time ends at {} at the latest, plus \
             their extra minutes",
            local_time(closes_ms)
        )
    } else {
        format!("; {writing} students are writing now")
    };
    let what = format!(
        "test {} {:?}: opens {}, closes {} (was {} to {}){cut}",
        input.test,
        stored.title,
        local_time(opens_ms),
        local_time(closes_ms),
        shown_text(stored.opens_ms),
        shown_text(stored.closes_ms),
    );
    let before = json!({ "opens": shown(stored.opens_ms), "closes": shown(stored.closes_ms),
                         "opens_ms": stored.opens_ms, "closes_ms": stored.closes_ms });
    let after = json!({ "opens": local_time(opens_ms), "closes": local_time(closes_ms),
                        "opens_ms": opens_ms, "closes_ms": closes_ms, "writing_now": writing });
    Ok(Outcome::new(what, None, before, after))
}

/// How many students of test `id` are writing now: their time runs.
async fn writing_now(connection: &mut PgConnection, id: i64) -> Result<usize, String> {
    let (times, _) = times(connection, Attempts::OfTest(id))
        .await
        .map_err(server("read a test's attempts"))?;
    Ok(times
        .values()
        .filter(|time| matches!(time, Time::Running { .. }))
        .count())
}

/// "Start now" of an on-site test.
async fn start_now(
    connection: &mut PgConnection,
    id: i64,
    stored: &Stored,
) -> Result<Outcome, String> {
    if !start_in(connection, id)
        .await
        .map_err(server("start a test"))?
    {
        return Err(format!(
            "test {id} started already at {}: `stop` ends it",
            shown_text(stored.starts_ms)
        ));
    }
    let starts_ms = stored_start(connection, id).await?;
    let what = format!(
        "test {id} {:?}: everyone's time starts now ({})",
        stored.title,
        local_time(starts_ms)
    );
    let before = json!({ "starts": shown(stored.starts_ms), "starts_ms": stored.starts_ms });
    let after = json!({ "starts": local_time(starts_ms), "starts_ms": starts_ms });
    Ok(Outcome::new(what, None, before, after))
}

/// When test `id` starts, as stored.
async fn stored_start(connection: &mut PgConnection, id: i64) -> Result<i64, String> {
    sqlx::query_scalar!(
        r#"SELECT (extract(epoch FROM starts_at) * 1000)::bigint AS "ms!"
           FROM assignments WHERE id = $1 AND starts_at IS NOT NULL"#,
        id
    )
    .fetch_one(connection)
    .await
    .map_err(server("read a test's start"))
}

/// "Stop the exam" of an on-site test: never undone.
async fn stop(connection: &mut PgConnection, id: i64, stored: &Stored) -> Result<Outcome, String> {
    let handed_in = stop_in(connection, id)
        .await
        .map_err(|error| failed("stop a test", &*error))?
        .ok_or_else(|| format!("test {id} has not started: nothing to stop"))?;
    let what = format!(
        "test {id} {:?} stopped: {handed_in} students writing now are handed in, and nobody joins \
         after it",
        stored.title
    );
    let mut outcome = Outcome::new(what, None, json!({}), json!({ "handed_in": handed_in }));
    outcome.undoable = false;
    outcome.after_commit = Some(AfterCommit::TestStopped(id));
    Ok(outcome)
}

/// Undoes `set_test_times` on `test` journalled with `before` and `after`.
///
/// # Errors
///
/// The message for the model: the times changed since, a student joined
/// since the start, or the server's failure.
pub async fn undo(
    connection: &mut PgConnection,
    test: i64,
    before: &Value,
    after: &Value,
) -> Result<String, String> {
    let stored = stored(connection, test).await?;
    if after.get("starts_ms").is_some() {
        return undo_start(connection, test, &stored, before, after).await;
    }
    let now = (stored.opens_ms, stored.closes_ms);
    if now != (after["opens_ms"].as_i64(), after["closes_ms"].as_i64()) {
        return Err("the test's times changed since".into());
    }
    let (Some(opens), Some(closes)) = (before["opens_ms"].as_i64(), before["closes_ms"].as_i64())
    else {
        return Err(failed("read journalled times", &"no times before"));
    };
    let saved = set_window_in(
        connection,
        test,
        &rfc3339_utc(moment(opens)?),
        &rfc3339_utc(moment(closes)?),
    )
    .await
    .map_err(|error| failed("set a test's times", &*error))?;
    if saved != Saved::Assignment(test) {
        return Err(format!("the app refused the times before ({saved:?})"));
    }
    Ok(format!(
        "test {test}: opens {}, closes {} again",
        local_time(opens),
        local_time(closes)
    ))
}

/// Puts an on-site test's start back while nobody joined.
async fn undo_start(
    connection: &mut PgConnection,
    test: i64,
    stored: &Stored,
    before: &Value,
    after: &Value,
) -> Result<String, String> {
    if stored.starts_ms != after["starts_ms"].as_i64() {
        return Err("the test's start changed since".into());
    }
    let joined = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM exam_attempts WHERE assignment_id = $1) AS "joined!""#,
        test
    )
    .fetch_one(&mut *connection)
    .await
    .map_err(server("read a test's attempts"))?;
    if joined {
        return Err("a student joined since the start, so it stays".into());
    }
    let starts_ms = before["starts_ms"].as_i64();
    sqlx::query!(
        "UPDATE assignments SET starts_at = to_timestamp($2::bigint / 1000.0) WHERE id = $1",
        test,
        starts_ms
    )
    .execute(&mut *connection)
    .await
    .map_err(server("put a test's start back"))?;
    Ok(starts_ms.map_or_else(
        || format!("test {test} waits for \"Start now\" again"),
        |ms| format!("test {test} starts at {} again", local_time(ms)),
    ))
}
