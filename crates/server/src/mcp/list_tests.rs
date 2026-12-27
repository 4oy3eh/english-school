//! `list_tests`: the school's tests with where each stands and how many of
//! its students joined, write now and handed in.

use std::collections::HashMap;

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::shared::{ToolResult, app_address, failed, local_time, test_link};
use crate::{
    AppState,
    attempts::{
        ledger::{Attempts, times},
        time::Time,
    },
    db,
};

/// Which tests to list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Which {
    /// Not over: upcoming, open, waiting for "Start now" or started.
    #[default]
    Open,
    /// Over: the window closed, or the teacher stopped it.
    Closed,
    /// Every test.
    All,
}

/// The input of `list_tests`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// `open` (the default), `closed` or `all`.
    #[serde(default)]
    pub state: Which,
}

/// The answer of `list_tests`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The tests, the latest to open or start first.
    pub tests: Vec<TestRow>,
}

/// One test.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TestRow {
    /// Test id, for the other tools.
    pub test_id: i64,
    /// Its title.
    pub title: String,
    /// The exam's title.
    pub exam: String,
    /// The exam's level, such as `A2_KEY`.
    pub level: String,
    /// `window` (each student starts when they like) or `on_site`
    /// (everyone at once).
    pub kind: String,
    /// In a window: `upcoming`, `open` or `closed`; on site:
    /// `waiting_for_start`, `started` or `stopped`.
    pub status: &'static str,
    /// When it opens (window) or started (on site), local time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// When the window closes or the teacher stopped it, local time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// Students on the test.
    pub students: u32,
    /// Students who started.
    pub joined: u32,
    /// Students whose time runs, or waits for their "Start".
    pub writing: u32,
    /// Students whose time stopped.
    pub handed_in: u32,
    /// The teacher's page of its results.
    pub link: String,
}

/// A test as stored, before its counts.
struct Stored {
    id: i64,
    title: String,
    exam: String,
    level: String,
    kind: String,
    opens_ms: Option<i64>,
    closes_ms: Option<i64>,
    starts_ms: Option<i64>,
    stopped_ms: Option<i64>,
    students: i64,
}

/// Lists the tests `params` asks for.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let read = async {
        let mut connection = state.pool.acquire().await?;
        let stored = stored_tests(&mut connection).await?;
        let counts = attempt_counts(&mut connection).await?;
        Ok::<_, db::Error>((stored, counts))
    };
    let (stored, counts) = read
        .await
        .map_err(|error| failed("list the tests", &*error))?;
    let app = app_address(state);
    let now_ms = time::OffsetDateTime::now_utc().unix_timestamp() * 1000;
    let tests = (stored.into_iter())
        .map(|test| row(test, &counts, now_ms, &app))
        .filter(|row| match params.state {
            Which::All => true,
            Which::Open => !is_over(row.status),
            Which::Closed => is_over(row.status),
        })
        .collect();
    Ok(Json(Answer { tests }))
}

/// Whether a test with `status` is over.
fn is_over(status: &str) -> bool {
    matches!(status, "closed" | "stopped")
}

/// The row of `test` with its `counts` (joined, writing, handed in) at
/// `now_ms`.
fn row(test: Stored, counts: &HashMap<i64, [u32; 3]>, now_ms: i64, app: &str) -> TestRow {
    let [joined, writing, handed_in] = counts.get(&test.id).copied().unwrap_or_default();
    let status = status(&test, now_ms);
    let (from, until) = if test.kind == "on_site" {
        (test.starts_ms, test.stopped_ms)
    } else {
        (test.opens_ms, test.closes_ms)
    };
    TestRow {
        link: test_link(app, test.id),
        test_id: test.id,
        title: test.title,
        exam: test.exam,
        level: test.level,
        kind: test.kind,
        status,
        from: from.map(local_time),
        until: until.map(local_time),
        students: u32::try_from(test.students).unwrap_or(u32::MAX),
        joined,
        writing,
        handed_in,
    }
}

/// Where `test` stands at `now_ms`.
fn status(test: &Stored, now_ms: i64) -> &'static str {
    if test.kind == "on_site" {
        return match (test.starts_ms, test.stopped_ms) {
            (_, Some(_)) => "stopped",
            (None, None) => "waiting_for_start",
            (Some(_), None) => "started",
        };
    }
    match (test.opens_ms, test.closes_ms) {
        (Some(opens), _) if now_ms < opens => "upcoming",
        (_, Some(closes)) if now_ms < closes => "open",
        _ => "closed",
    }
}

/// Every test with its exam's title and level, the latest first.
async fn stored_tests(connection: &mut PgConnection) -> Result<Vec<Stored>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT a.id, a.title, a.kind, v.title AS "exam!", v.level AS "level!",
                  (extract(epoch FROM a.opens_at) * 1000)::bigint AS opens_ms,
                  (extract(epoch FROM a.closes_at) * 1000)::bigint AS closes_ms,
                  (extract(epoch FROM a.starts_at) * 1000)::bigint AS starts_ms,
                  (extract(epoch FROM a.stopped_at) * 1000)::bigint AS stopped_ms,
                  (SELECT count(*) FROM assignment_students s
                   WHERE s.assignment_id = a.id) AS "students!"
           FROM assignments a
           CROSS JOIN LATERAL (
               SELECT title, level FROM exam_versions WHERE exam_id = a.exam_id
               ORDER BY state = 'published' DESC, number DESC LIMIT 1) v
           ORDER BY coalesce(a.opens_at, a.starts_at) DESC NULLS FIRST, a.id DESC"#
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| Stored {
            id: row.id,
            title: row.title,
            exam: row.exam,
            level: row.level,
            kind: row.kind,
            opens_ms: row.opens_ms,
            closes_ms: row.closes_ms,
            starts_ms: row.starts_ms,
            stopped_ms: row.stopped_ms,
            students: row.students,
        })
        .collect())
}

/// Per test: how many attempts there are, how many have time running or
/// waiting, how many stopped.
async fn attempt_counts(
    connection: &mut PgConnection,
) -> Result<HashMap<i64, [u32; 3]>, sqlx::Error> {
    let attempts =
        sqlx::query!("SELECT id, assignment_id FROM exam_attempts WHERE replaced_at IS NULL")
            .fetch_all(&mut *connection)
            .await?;
    let (times, _) = times(connection, Attempts::All).await?;
    let mut counts: HashMap<i64, [u32; 3]> = HashMap::new();
    for attempt in attempts {
        let entry = counts.entry(attempt.assignment_id).or_default();
        entry[0] += 1;
        match times.get(&attempt.id) {
            Some(Time::Stopped {
                waiting_minutes: 0, ..
            }) => entry[2] += 1,
            Some(_) => entry[1] += 1,
            None => {}
        }
    }
    Ok(counts)
}
