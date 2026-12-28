//! Reading what the runner pages recorded, for one attempt or for every
//! attempt of a test, and the strongest flag of each attempt for the
//! results table.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::{
    events::{InputStats, Kind, NOT_FOR_RULES},
    rules::{Flag, Severity, evaluate},
};
use crate::{
    attempts::time::rfc3339,
    db,
    exams::content::{from_text, to_text},
};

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
    /// The item, for an answer, a paste, an insert or an open.
    pub(super) item_id: Option<i64>,
    /// How many characters were pasted or inserted.
    pub(super) chars: Option<i32>,
    /// A refused paste: its text, the first 4000 code points; none before
    /// 2026-12-28, when only the length was kept. Written by a student.
    pub(super) refused_text: Option<String>,
    /// The browser's input type of an insert.
    pub(super) input_type: Option<String>,
    /// Whether a script made an insert.
    pub(super) scripted: Option<bool>,
    /// A page load or a device's info: the browser's id kept in its
    /// storage.
    pub(super) device: Option<String>,
    /// A page load: the browser's User-Agent.
    pub(super) user_agent: Option<String>,
    /// A move: the part on screen, none for the review; paragraphs on
    /// screen: the part whose text it is.
    pub(super) section_id: Option<i64>,
    /// A device's info: its model, when the browser told it.
    pub(super) model: Option<String>,
    /// A device's info: the screen's width in CSS pixels.
    pub(super) screen_w: Option<i32>,
    /// A device's info: the screen's height in CSS pixels.
    pub(super) screen_h: Option<i32>,
    /// A device's info: the pixel ratio, in percent.
    pub(super) dpr_pct: Option<i16>,
    /// Paragraphs on screen: the first, from 0.
    pub(super) para_from: Option<i16>,
    /// Paragraphs on screen: the last, from 0.
    pub(super) para_to: Option<i16>,
    /// How the text of the item's field arrived; none before 2026-12-28.
    pub(super) input_stats: Option<InputStats>,
    /// A translation: the language the page was translated into, when the
    /// translator told it.
    pub(super) translated_to: Option<String>,
    /// A translation: what showed it (`class`, `lang`, `font`,
    /// `sentinel`, comma separated).
    pub(super) detected_by: Option<String>,
    /// When the server got it, RFC 3339 in UTC.
    pub(super) received_at: String,
    /// When the server got it, in milliseconds since the epoch: the
    /// behaviour timeline places a page's events by it (`timeline`).
    #[serde(skip)]
    pub(super) received_ms: i64,
}

/// Which attempts to read.
#[derive(Clone, Copy)]
pub(super) enum Scope {
    /// One attempt.
    Attempt(i64),
    /// Every current attempt of a test (a replaced one is read by its id).
    Test(i64),
}

/// Which kinds of event to read.
#[derive(Clone, Copy)]
pub(super) enum Kinds {
    /// Every kind: the teacher's list.
    All,
    /// Only the kinds the rules read.
    ForRules,
}

impl Kinds {
    /// The stored names of the kinds left out.
    fn skipped(self) -> Result<Vec<String>, serde_json::Error> {
        match self {
            Self::All => Ok(Vec::new()),
            Self::ForRules => NOT_FOR_RULES.iter().map(to_text).collect(),
        }
    }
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

/// One stored event with its attempt, as read.
struct EventRow {
    /// The attempt it belongs to.
    attempt_id: i64,
    /// The stored kind.
    kind: String,
    /// See [`RecordedEvent`].
    page: String,
    /// See [`RecordedEvent`].
    seq: i32,
    /// See [`RecordedEvent`].
    page_ms: i64,
    /// See [`RecordedEvent`].
    item_id: Option<i64>,
    /// See [`RecordedEvent`].
    chars: Option<i32>,
    /// See [`RecordedEvent`].
    refused_text: Option<String>,
    /// See [`RecordedEvent`].
    input_type: Option<String>,
    /// See [`RecordedEvent`].
    scripted: Option<bool>,
    /// See [`RecordedEvent`].
    device: Option<String>,
    /// See [`RecordedEvent`].
    user_agent: Option<String>,
    /// See [`RecordedEvent`].
    section_id: Option<i64>,
    /// See [`RecordedEvent`].
    model: Option<String>,
    /// See [`RecordedEvent`].
    screen_w: Option<i32>,
    /// See [`RecordedEvent`].
    screen_h: Option<i32>,
    /// See [`RecordedEvent`].
    dpr_pct: Option<i16>,
    /// See [`RecordedEvent`].
    para_from: Option<i16>,
    /// See [`RecordedEvent`].
    para_to: Option<i16>,
    /// See [`RecordedEvent`].
    translated_to: Option<String>,
    /// See [`RecordedEvent`].
    detected_by: Option<String>,
    /// The stored counts, read by [`InputStats::from_slice`].
    input_stats: Option<Vec<i32>>,
    /// See [`RecordedEvent`].
    received_ms: i64,
}

impl EventRow {
    /// The event of the row.
    fn into_event(self) -> Result<RecordedEvent, serde_json::Error> {
        Ok(RecordedEvent {
            kind: from_text(&self.kind)?,
            page: self.page,
            seq: self.seq,
            page_ms: self.page_ms,
            item_id: self.item_id,
            chars: self.chars,
            refused_text: self.refused_text,
            input_type: self.input_type,
            scripted: self.scripted,
            device: self.device,
            user_agent: self.user_agent,
            section_id: self.section_id,
            model: self.model,
            screen_w: self.screen_w,
            screen_h: self.screen_h,
            dpr_pct: self.dpr_pct,
            para_from: self.para_from,
            para_to: self.para_to,
            translated_to: self.translated_to,
            detected_by: self.detected_by,
            input_stats: self.input_stats.as_deref().and_then(InputStats::from_slice),
            received_at: rfc3339(self.received_ms),
            received_ms: self.received_ms,
        })
    }
}

/// The events of `kinds` of the attempts in `scope`, by attempt: page
/// loads in the order their first event came, each in the page's order.
///
/// # Errors
///
/// Fails when the database fails or a stored kind does not read.
pub(super) async fn events_of(
    connection: &mut PgConnection,
    scope: Scope,
    kinds: Kinds,
) -> Result<HashMap<i64, Vec<RecordedEvent>>, db::Error> {
    let (attempt, test) = scope.filters();
    let skipped = kinds.skipped()?;
    let rows = sqlx::query_as!(
        EventRow,
        r#"SELECT e.attempt_id, e.kind, e.page, e.seq, e.page_ms, e.item_id, e.chars,
                  e.input_type, e.scripted, e.device, e.user_agent, e.section_id, e.model,
                  e.screen_w, e.screen_h, e.dpr_pct, e.para_from, e.para_to, e.refused_text,
                  e.translated_to, e.detected_by, e.input_stats,
                  (extract(epoch FROM e.received_at) * 1000)::bigint AS "received_ms!"
           FROM integrity_events e
           JOIN exam_attempts t ON t.id = e.attempt_id
           WHERE ($1::bigint IS NULL OR e.attempt_id = $1)
             AND ($2::bigint IS NULL OR (t.assignment_id = $2 AND t.replaced_at IS NULL))
             AND NOT e.kind = ANY($3)
           ORDER BY e.attempt_id, min(e.received_at) OVER (PARTITION BY e.attempt_id, e.page),
                    e.page, e.page_ms, e.seq"#,
        attempt,
        test,
        &skipped
    )
    .fetch_all(connection)
    .await?;
    let mut by_attempt: HashMap<i64, Vec<RecordedEvent>> = HashMap::new();
    for row in rows {
        let attempt = row.attempt_id;
        by_attempt
            .entry(attempt)
            .or_default()
            .push(row.into_event()?);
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
             AND ($2::bigint IS NULL OR (t.assignment_id = $2 AND t.replaced_at IS NULL))"#,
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

/// The flags of every attempt of test `test` that has one, by attempt,
/// strongest first. Advisory: nothing that grades reads them.
///
/// # Errors
///
/// Fails when the database fails or a stored kind does not read.
pub async fn flags_of_test(
    connection: &mut PgConnection,
    test: i64,
) -> Result<HashMap<i64, Vec<Flag>>, db::Error> {
    let events = events_of(connection, Scope::Test(test), Kinds::ForRules).await?;
    let lengths = answer_lengths(connection, Scope::Test(test)).await?;
    let no_answers = HashMap::new();
    Ok((events.into_iter())
        .filter_map(|(attempt, list)| {
            let answers = lengths.get(&attempt).unwrap_or(&no_answers);
            let flags = evaluate(&list, answers);
            (!flags.is_empty()).then_some((attempt, flags))
        })
        .collect())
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
    Ok((flags_of_test(connection, test).await?.into_iter())
        .filter_map(|(attempt, flags)| {
            let strongest = flags.iter().map(|flag| flag.severity).max();
            strongest.map(|severity| (attempt, severity))
        })
        .collect())
}
