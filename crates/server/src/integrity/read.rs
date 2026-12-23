//! Reading what the runner pages recorded, for one attempt or for every
//! attempt of a test, and the strongest flag of each attempt for the
//! results table.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::{
    events::Kind,
    rules::{Severity, evaluate},
};
use crate::{attempts::time::rfc3339, db, exams::content::from_text};

/// An event the runner page recorded.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct RecordedEvent {
    /// What happened.
    pub(super) kind: Kind,
    /// The page load it happened on.
    pub(super) page: String,
    /// Its number on the page.
    pub(super) seq: i32,
    /// Milliseconds since the page opened, by the page's clock.
    pub(super) page_ms: i64,
    /// The item, for an answer, a paste or an insert.
    pub(super) item_id: Option<i64>,
    /// How many characters were pasted or inserted.
    pub(super) chars: Option<i32>,
    /// The browser's input type of an insert.
    pub(super) input_type: Option<String>,
    /// Whether a script made an insert.
    pub(super) scripted: Option<bool>,
    /// A page load: the browser's id kept in its storage.
    pub(super) device: Option<String>,
    /// A page load: the browser's User-Agent.
    pub(super) user_agent: Option<String>,
    /// When the server got it, RFC 3339 in UTC.
    pub(super) received_at: String,
}

/// Which attempts to read.
#[derive(Clone, Copy)]
pub(super) enum Scope {
    /// One attempt.
    Attempt(i64),
    /// Every attempt of a test.
    Test(i64),
}

impl Scope {
    /// The attempt and the test to filter by; one of them is `None`.
    const fn filters(self) -> (Option<i64>, Option<i64>) {
        match self {
            Self::Attempt(attempt) => (Some(attempt), None),
            Self::Test(test) => (None, Some(test)),
        }
    }
}

/// The events of the attempts in `scope`, by attempt: page loads in the
/// order their first event came, each in the page's order.
///
/// # Errors
///
/// Fails when the database fails or a stored kind does not read.
pub(super) async fn events_of(
    connection: &mut PgConnection,
    scope: Scope,
) -> Result<HashMap<i64, Vec<RecordedEvent>>, db::Error> {
    let (attempt, test) = scope.filters();
    let rows = sqlx::query!(
        r#"SELECT e.attempt_id, e.kind, e.page, e.seq, e.page_ms, e.item_id, e.chars,
                  e.input_type, e.scripted, e.device, e.user_agent,
                  (extract(epoch FROM e.received_at) * 1000)::bigint AS "received_ms!"
           FROM integrity_events e
           JOIN exam_attempts t ON t.id = e.attempt_id
           WHERE ($1::bigint IS NULL OR e.attempt_id = $1)
             AND ($2::bigint IS NULL OR t.assignment_id = $2)
           ORDER BY e.attempt_id, min(e.received_at) OVER (PARTITION BY e.attempt_id, e.page),
                    e.page, e.page_ms, e.seq"#,
        attempt,
        test
    )
    .fetch_all(connection)
    .await?;
    let mut by_attempt: HashMap<i64, Vec<RecordedEvent>> = HashMap::new();
    for row in rows {
        by_attempt
            .entry(row.attempt_id)
            .or_default()
            .push(RecordedEvent {
                kind: from_text(&row.kind)?,
                page: row.page,
                seq: row.seq,
                page_ms: row.page_ms,
                item_id: row.item_id,
                chars: row.chars,
                input_type: row.input_type,
                scripted: row.scripted,
                device: row.device,
                user_agent: row.user_agent,
                received_at: rfc3339(row.received_ms),
            });
    }
    Ok(by_attempt)
}

/// The length in characters of every saved answer of the attempts in
/// `scope`: by attempt, then by item.
///
/// # Errors
///
/// Fails when the database fails.
pub(super) async fn answer_lengths(
    connection: &mut PgConnection,
    scope: Scope,
) -> Result<HashMap<i64, HashMap<i64, i64>>, sqlx::Error> {
    let (attempt, test) = scope.filters();
    let rows = sqlx::query!(
        r#"SELECT a.attempt_id, a.item_id, char_length(a.answer)::bigint AS "chars!"
           FROM attempt_answers a
           JOIN exam_attempts t ON t.id = a.attempt_id
           WHERE ($1::bigint IS NULL OR a.attempt_id = $1)
             AND ($2::bigint IS NULL OR t.assignment_id = $2)"#,
        attempt,
        test
    )
    .fetch_all(connection)
    .await?;
    let mut by_attempt: HashMap<i64, HashMap<i64, i64>> = HashMap::new();
    for row in rows {
        by_attempt
            .entry(row.attempt_id)
            .or_default()
            .insert(row.item_id, row.chars);
    }
    Ok(by_attempt)
}

/// The strongest flag of every attempt of test `test` that has one, by
/// attempt. Advisory: nothing that grades reads it.
///
/// # Errors
///
/// Fails when the database fails or a stored kind does not read.
pub async fn strongest_flags(
    connection: &mut PgConnection,
    test: i64,
) -> Result<HashMap<i64, Severity>, db::Error> {
    let events = events_of(connection, Scope::Test(test)).await?;
    let lengths = answer_lengths(connection, Scope::Test(test)).await?;
    let no_answers = HashMap::new();
    Ok((events.into_iter())
        .filter_map(|(attempt, list)| {
            let answers = lengths.get(&attempt).unwrap_or(&no_answers);
            let flags = evaluate(&list, answers);
            flags
                .iter()
                .map(|flag| flag.severity)
                .max()
                .map(|severity| (attempt, severity))
        })
        .collect())
}
