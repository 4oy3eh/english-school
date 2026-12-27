//! Claude Code's integrity reviews (`integrity_reviews`, `review_flags`,
//! migration 0031): the signs of cheating it found in a part or a whole
//! attempt. Written by the MCP tools (`mcp::flags`), read here for the
//! teacher's pages and the MCP answers. Advisory: nothing that grades
//! reads them, and only teachers see them.
//!
//! A flag is current while its review is not undone, the flag is not
//! withdrawn, and no later review that is not undone covers its part: a
//! review of the same part, or of the whole attempt.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use utoipa::ToSchema;

use crate::{attempts::time::rfc3339, db, exams::content::from_text};

/// A sign of cheating, as the `integrity-review` skill names it (its
/// section 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    /// A leave, a return and a refused paste of about the answer's length.
    BlockedPasteAfterReturn,
    /// Another device during the attempt, or two at once.
    SecondDevice,
    /// Right answers clicked right after returns, with no time to read the
    /// question before leaving.
    AnswersKnownBeforeReturn,
    /// Text a script or an extension typed.
    ScriptedInput,
    /// Minutes without an event, then a burst of right answers.
    SilenceThenBurst,
    /// Writing typed too evenly, as if copied from another screen.
    EvenTyping,
    /// A level far from the student's other work.
    LevelMismatch,
    /// A text grown in long even inserts, never revised.
    LongEvenInserts,
    /// Deleted text in another language, level or about another question.
    DeletedForeignText,
    /// Slower than the peers on short questions, much faster on long texts.
    PaceInversion,
    /// A long text read faster than a fast native reader.
    FasterThanNative,
    /// The first answer of a part sooner than reading its text could take.
    TextBeforeReading,
    /// Right answers about text that was never on screen.
    AnswersWithoutText,
    /// An answer that gives instructions to an AI.
    PromptInjection,
    /// Another sign: the evidence says which.
    Other,
}

/// How sure Claude is of a sign; never "certain".
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Worth knowing, not worth a talk alone.
    Low,
    /// Worth a look with the other signs.
    Medium,
    /// Worth putting to the student.
    High,
}

/// A current flag of Claude Code's review.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ClaudeFlag {
    /// The flag's id.
    pub id: i64,
    /// The part the sign is in; none for the whole attempt.
    pub section_id: Option<i64>,
    /// The part's title.
    pub part: Option<String>,
    /// The sign.
    pub sign: Sign,
    /// How sure.
    pub confidence: Confidence,
    /// What was seen, with the numbers, in Claude's words.
    pub evidence: String,
    /// Raised while the attempt's time still ran, before the peers were
    /// done.
    pub during_test: bool,
    /// The model that raised it.
    pub model_id: String,
    /// When, RFC 3339 in UTC.
    pub at: String,
}

/// The current flags of attempt `attempt`, or of every attempt of test
/// `test`, by attempt, strongest first.
///
/// # Errors
///
/// Fails when the database fails or a stored sign does not read.
pub async fn current_flags(
    connection: &mut PgConnection,
    attempt: Option<i64>,
    test: Option<i64>,
) -> Result<HashMap<i64, Vec<ClaudeFlag>>, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT f.id, r.attempt_id, f.section_id, s.title AS "part?", f.sign, f.confidence,
                  f.evidence, r.during_test, r.model_id,
                  (extract(epoch FROM r.at) * 1000)::bigint AS "at_ms!"
           FROM review_flags f
           JOIN integrity_reviews r ON r.id = f.review_id
           JOIN exam_attempts a ON a.id = r.attempt_id
           LEFT JOIN exam_sections s ON s.id = f.section_id
           WHERE r.undone_at IS NULL AND f.withdrawn_at IS NULL
             AND ($1::bigint IS NULL OR r.attempt_id = $1)
             AND ($2::bigint IS NULL OR (a.assignment_id = $2 AND a.replaced_at IS NULL))
             AND NOT EXISTS (
                 SELECT 1 FROM integrity_reviews later
                 WHERE later.attempt_id = r.attempt_id AND later.undone_at IS NULL
                   AND later.id > r.id
                   AND (later.section_id IS NULL OR later.section_id = f.section_id))
           ORDER BY f.id"#,
        attempt,
        test
    )
    .fetch_all(connection)
    .await?;
    let mut by_attempt: HashMap<i64, Vec<ClaudeFlag>> = HashMap::new();
    for row in rows {
        by_attempt
            .entry(row.attempt_id)
            .or_default()
            .push(ClaudeFlag {
                id: row.id,
                section_id: row.section_id,
                part: row.part,
                sign: from_text(&row.sign)?,
                confidence: from_text(&row.confidence)?,
                evidence: row.evidence,
                during_test: row.during_test,
                model_id: row.model_id,
                at: rfc3339(row.at_ms),
            });
    }
    for flags in by_attempt.values_mut() {
        flags.sort_by_key(|flag| Reverse(flag.confidence));
    }
    Ok(by_attempt)
}

/// The strongest current flag of every attempt of test `test` that has
/// one, by attempt.
///
/// # Errors
///
/// Fails when the database fails or a stored sign does not read.
pub async fn strongest_of_test(
    connection: &mut PgConnection,
    test: i64,
) -> Result<HashMap<i64, Confidence>, db::Error> {
    Ok((current_flags(connection, None, Some(test))
        .await?
        .into_iter())
    .filter_map(|(attempt, flags)| {
        let strongest = flags.iter().map(|flag| flag.confidence).max();
        strongest.map(|confidence| (attempt, confidence))
    })
    .collect())
}

/// The attempts of test `test` whose whole attempt Claude Code reviewed
/// after their time stopped, by a review not undone.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn reviewed_of_test(
    connection: &mut PgConnection,
    test: i64,
) -> Result<HashSet<i64>, sqlx::Error> {
    let rows = sqlx::query_scalar!(
        "SELECT DISTINCT r.attempt_id
         FROM integrity_reviews r JOIN exam_attempts a ON a.id = r.attempt_id
         WHERE a.assignment_id = $1 AND a.replaced_at IS NULL AND r.section_id IS NULL
           AND NOT r.during_test AND r.undone_at IS NULL",
        test
    )
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().collect())
}
