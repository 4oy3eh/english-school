//! `test_status`: one test as it runs, per student: joined, the part on
//! screen, minutes left, handed in when, flags. Replaces the hourly SQL of
//! the exam monitor over ssh.

use std::collections::HashMap;

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::{
    shared::{ToolResult, app_address, failed, local_time, test_title, work_link},
    views::{ClaudeFlagView, FlagView, TimeView},
};
use crate::{
    AppState,
    attempts::{
        ledger::{Attempts, times},
        time::{AttemptTime, Time},
    },
    db,
    integrity::{
        read::flags_of_test,
        reviews::{ClaudeFlag, current_flags},
        rules::Flag,
    },
};

/// Longest look back of `handed_in_since_minutes`: a week.
const MAX_SINCE_MINUTES: u32 = 7 * 24 * 60;

/// The input of `test_status`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// The test's id, from `list_tests`.
    pub test_id: i64,
    /// Keep only the students who handed in within this many minutes
    /// (such as 60 for "the last hour"), at most a week.
    pub handed_in_since_minutes: Option<u32>,
}

/// The answer of `test_status`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The test's id.
    pub test_id: i64,
    /// Its title.
    pub title: String,
    /// Its students, by username.
    pub students: Vec<StudentRow>,
}

/// One student of the test.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StudentRow {
    /// The student's id.
    pub student_id: i64,
    /// The username.
    pub username: String,
    /// Where the student's time stands.
    pub time: TimeView,
    /// The part last on the student's screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// When the time stopped for good (submitted or out of time), local.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handed_in_at: Option<String>,
    /// The integrity rules' flags, strongest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<FlagView>,
    /// The flags of your own integrity review, strongest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub claude_flags: Vec<ClaudeFlagView>,
    /// The teacher's page of the student's work.
    pub link: String,
}

/// A student as stored: id, username, attempt and the part on screen.
struct Stored {
    student_id: i64,
    username: String,
    attempt_id: Option<i64>,
    part: Option<String>,
}

/// What the answer is built from: the students, the attempts' times and
/// the clock they were read at, the rules' flags and Claude Code's by
/// attempt.
type Read = (
    Vec<Stored>,
    HashMap<i64, Time>,
    i64,
    HashMap<i64, Vec<Flag>>,
    HashMap<i64, Vec<ClaudeFlag>>,
);

/// Reads test `params.test_id` as it stands now.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let since = params.handed_in_since_minutes;
    if since.is_some_and(|minutes| minutes == 0 || minutes > MAX_SINCE_MINUTES) {
        return Err(format!(
            "handed_in_since_minutes is 1 to {MAX_SINCE_MINUTES}, or left out for everyone"
        ));
    }
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a test", &e))?;
    let title = test_title(&mut connection, params.test_id).await?;
    let (rows, times, now_ms, mut flags, mut claude) = read(&mut connection, params.test_id)
        .await
        .map_err(|error| failed("read a test", &*error))?;
    let app = app_address(state);
    let since_ms = since.map(|minutes| now_ms - i64::from(minutes) * 60_000);
    let students = (rows.into_iter())
        .filter_map(|row| {
            let time = row
                .attempt_id
                .and_then(|attempt| times.get(&attempt).copied());
            let handed_in_ms = handed_in(time);
            if since_ms.is_some_and(|since_ms| handed_in_ms.is_none_or(|at| at < since_ms)) {
                return None;
            }
            let flags = (row.attempt_id).and_then(|attempt| flags.remove(&attempt));
            let claude = (row.attempt_id).and_then(|attempt| claude.remove(&attempt));
            Some(StudentRow {
                link: work_link(&app, params.test_id, row.student_id),
                student_id: row.student_id,
                username: row.username,
                time: TimeView::of(time.map(|time| AttemptTime::new(time, now_ms)).as_ref()),
                part: row.part,
                handed_in_at: handed_in_ms.map(local_time),
                flags: FlagView::all(&flags.unwrap_or_default()),
                claude_flags: ClaudeFlagView::all(&claude.unwrap_or_default()),
            })
        })
        .collect();
    let test_id = params.test_id;
    Ok(Json(Answer {
        test_id,
        title,
        students,
    }))
}

/// The students of test `test` with their attempts, the times and flags.
async fn read(connection: &mut PgConnection, test: i64) -> Result<Read, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT s.student_id, u.username, t.id AS "attempt_id?", p.title AS "part?"
           FROM assignment_students s
           JOIN users u ON u.id = s.student_id
           LEFT JOIN exam_attempts t
               ON t.assignment_id = s.assignment_id AND t.student_id = s.student_id
                   AND t.replaced_at IS NULL
           LEFT JOIN exam_sections p ON p.id = t.section_id
           WHERE s.assignment_id = $1
           ORDER BY lower(u.username)"#,
        test
    )
    .fetch_all(&mut *connection)
    .await?;
    let (times, now_ms) = times(&mut *connection, Attempts::OfTest(test)).await?;
    let flags = flags_of_test(connection, test).await?;
    let claude = current_flags(connection, None, Some(test)).await?;
    let rows = (rows.into_iter())
        .map(|row| Stored {
            student_id: row.student_id,
            username: row.username,
            attempt_id: row.attempt_id,
            part: row.part,
        })
        .collect();
    Ok((rows, times, now_ms, flags, claude))
}

/// When `time` stopped for good: no minutes wait for the student.
fn handed_in(time: Option<Time>) -> Option<i64> {
    match time {
        Some(Time::Stopped {
            at_ms,
            waiting_minutes: 0,
            ..
        }) => Some(at_ms),
        _ => None,
    }
}
