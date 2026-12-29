//! The Listening clue times of an exam (`docs/MCP.md`, step 12): when each
//! Listening answer is heard, read from the content folder's
//! `assets-src/listening-clues.json` next to the exam file and stored with
//! the exam's items in `listening_clue_items` and `listening_clues`.
//!
//! The content repository's `tools/listening_clues.py` makes the file with
//! the exam, from word-level transcripts of the recordings: per question
//! its id in the exam file, its recording, its number in the Listening
//! paper, its options and its clues (hearing, start and end in seconds of
//! the recording). Only the times are stored, never the words heard.
//!
//! The behaviour timeline finds an item's clues by [`heard_key`], so the
//! same question in another group's test, or with a key widened later,
//! finds them too.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;

use super::import::ImportError;

/// The clue file's name, in the exam folder's `assets-src`.
pub const CLUE_FILE: &str = "listening-clues.json";

/// The longest recording a clue may lie in: a day, as a track's position.
const MAX_MS: f64 = 86_400_000.0;

/// A clue file as `tools/listening_clues.py` writes it; fields not listed
/// (the words heard, the method, notes) are ignored.
#[derive(Debug, Deserialize)]
pub struct ClueFile {
    /// The recordings by the name the exam's stimulus gives them.
    files: BTreeMap<String, SourceRecording>,
    /// The questions placed.
    questions: Vec<SourceQuestion>,
}

/// A recording of [`ClueFile`].
#[derive(Debug, Deserialize)]
struct SourceRecording {
    /// Its length in seconds.
    duration: f64,
}

/// A question of [`ClueFile`].
#[derive(Debug, Deserialize)]
struct SourceQuestion {
    /// Its id in the exam file.
    item_id: String,
    /// Its number in the Listening paper.
    number: i16,
    /// The recording it plays under.
    file: String,
    /// Options to choose from; 0 for a written answer.
    #[serde(default)]
    choices: i16,
    /// `high`, `medium` or `low`.
    #[serde(default)]
    confidence: Option<String>,
    /// When its answer is heard.
    clues: Vec<SourceClue>,
}

/// A clue of [`SourceQuestion`].
#[derive(Debug, Deserialize)]
struct SourceClue {
    /// 1 or 2; 0 when unknown.
    hearing: i16,
    /// Seconds of the recording.
    start: f64,
    /// Seconds of the recording.
    end: f64,
}

/// What [`store_clues`] stored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoredClues {
    /// Items given clues (one question may be an item of several versions).
    pub items: usize,
    /// Clues stored.
    pub clues: usize,
    /// Items whose clues were there before and were replaced.
    pub replaced: usize,
}

/// The clue file next to the exam file `exam_file`.
#[must_use]
pub fn clue_path(exam_file: &Path) -> PathBuf {
    (exam_file.parent().unwrap_or(Path::new(".")))
        .join("assets-src")
        .join(CLUE_FILE)
}

/// The clue file of the exam file `exam_file`; none when there is none.
///
/// # Errors
///
/// Fails when the file exists and cannot be read, or is not a clue file.
pub async fn read_clues(exam_file: &Path) -> Result<Option<ClueFile>, ImportError> {
    let path = clue_path(exam_file);
    let text = match tokio::fs::read_to_string(&path).await {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(ImportError::File(path, error)),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| ImportError::Invalid(format!("{CLUE_FILE}: {error}")))
}

/// What a Listening question asks, without its id or its key: its prompt
/// (spaces collapsed, lower case), its picture and each option's text or
/// picture, as one comparable text (`heard_key` of `review.py`).
#[must_use]
pub fn heard_key(content: &Value) -> String {
    let prompt = (text_of(content.get("prompt")).split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let image = [content.get("image"), content.get("asset_id")]
        .into_iter()
        .map(text_of)
        .find(|found| !found.is_empty())
        .unwrap_or_default();
    let options: Vec<&str> = (content.get("options").and_then(Value::as_array))
        .into_iter()
        .flatten()
        .filter(|option| option.is_object())
        .map(|option| {
            [option.get("text"), option.get("asset_id")]
                .into_iter()
                .map(text_of)
                .find(|found| !found.is_empty())
                .unwrap_or_default()
        })
        .collect();
    json!([prompt, image, options]).to_string()
}

/// The text of a JSON string; empty for anything else.
fn text_of(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}

/// A Listening item of an exam: its id and content, and its id in the
/// exam file.
struct ExamItem {
    /// The item.
    id: i64,
    /// Its content as stored.
    content: Value,
    /// Its id in the exam file.
    source: String,
}

/// Stores the clues of `file` for every version of exam `exam`, replacing
/// the clues its items had.
///
/// # Errors
///
/// Refuses a file that names a question or a recording the exam lacks, or
/// a time out of its recording; fails when the database fails. Nothing is
/// stored then, as long as the caller rolls its transaction back.
pub async fn store_clues(
    connection: &mut PgConnection,
    exam: i64,
    file: &ClueFile,
) -> Result<StoredClues, ImportError> {
    let items = listening_items(connection, exam).await?;
    let recordings: Vec<String> =
        sqlx::query_scalar!("SELECT name FROM exam_assets WHERE exam_id = $1", exam)
            .fetch_all(&mut *connection)
            .await?;
    let ids: Vec<i64> = items.iter().map(|item| item.id).collect();
    let replaced = sqlx::query!(
        "DELETE FROM listening_clue_items WHERE item_id = ANY($1)",
        &ids
    )
    .execute(&mut *connection)
    .await?
    .rows_affected();
    let mut stored = StoredClues {
        replaced: usize::try_from(replaced).unwrap_or(usize::MAX),
        ..StoredClues::default()
    };
    for question in &file.questions {
        let length = recording_ms(file, question, &recordings)?;
        let clues = clue_times(question, length)?;
        let confidence = confidence(question)?;
        let same: Vec<&ExamItem> = (items.iter())
            .filter(|item| item.source == question.item_id)
            .collect();
        if same.is_empty() {
            return Err(invalid(&format!(
                "question {} is not a Listening question of the exam",
                question.item_id
            )));
        }
        for item in same {
            let row = ClueRow {
                item: item.id,
                key: heard_key(&item.content),
                length,
                confidence,
            };
            insert(connection, question, &row, &clues).await?;
            stored.items += 1;
            stored.clues += clues.len();
        }
    }
    Ok(stored)
}

/// Every Listening item of every version of exam `exam`.
async fn listening_items(
    connection: &mut PgConnection,
    exam: i64,
) -> Result<Vec<ExamItem>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT i.id, i.content, i.content->>'id' AS source
           FROM exam_items i
           JOIN exam_sections s ON s.id = i.section_id
           JOIN exam_versions v ON v.id = s.version_id
           WHERE v.exam_id = $1 AND s.skill = 'listening'"#,
        exam
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| ExamItem {
            id: row.id,
            content: row.content,
            source: row.source.unwrap_or_default(),
        })
        .collect())
}

/// What one item's row holds besides the question's own fields.
struct ClueRow<'a> {
    /// The item.
    item: i64,
    /// Its [`heard_key`].
    key: String,
    /// Its recording's length in milliseconds.
    length: i32,
    /// The clue file's confidence.
    confidence: Option<&'a str>,
}

/// Inserts the clue row of `row` and its `clues` (hearing, start, end).
async fn insert(
    connection: &mut PgConnection,
    question: &SourceQuestion,
    row: &ClueRow<'_>,
    clues: &[(i16, i32, i32)],
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO listening_clue_items
             (item_id, heard_key, recording, recording_ms, number, choices, confidence)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        row.item,
        row.key,
        question.file,
        row.length,
        question.number,
        question.choices,
        row.confidence
    )
    .execute(&mut *connection)
    .await?;
    for &(hearing, start, end) in clues {
        sqlx::query!(
            "INSERT INTO listening_clues (item_id, hearing, start_ms, end_ms)
             VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
            row.item,
            hearing,
            start,
            end
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// The length of `question`'s recording in milliseconds, refused when the
/// file does not list it or the exam has no such recording.
fn recording_ms(
    file: &ClueFile,
    question: &SourceQuestion,
    recordings: &[String],
) -> Result<i32, ImportError> {
    let name = &question.file;
    let recording = (file.files.get(name)).ok_or_else(|| {
        invalid(&format!(
            "question {}: no recording {name}",
            question.item_id
        ))
    })?;
    if !recordings.contains(name) {
        return Err(invalid(&format!("the exam has no recording {name}")));
    }
    milliseconds(recording.duration)
        .filter(|length| *length > 0)
        .ok_or_else(|| invalid(&format!("recording {name}: no length")))
}

/// The clues of `question` in milliseconds, refused when a clue ends before
/// it starts or lies outside a recording of `length` milliseconds (a second
/// of rounding allowed).
fn clue_times(question: &SourceQuestion, length: i32) -> Result<Vec<(i16, i32, i32)>, ImportError> {
    let wrong = || {
        invalid(&format!(
            "question {}: a clue out of its recording",
            question.item_id
        ))
    };
    if question.number <= 0 || question.choices < 0 {
        return Err(invalid(&format!(
            "question {}: a number from 1 and choices from 0",
            question.item_id
        )));
    }
    (question.clues.iter())
        .map(|clue| {
            let start = milliseconds(clue.start).ok_or_else(wrong)?;
            let end = milliseconds(clue.end).ok_or_else(wrong)?;
            let fits = clue.hearing >= 0 && start <= end && end <= length.saturating_add(1000);
            fits.then_some((clue.hearing, start, end)).ok_or_else(wrong)
        })
        .collect()
}

/// The confidence of `question`, refused when not `high`, `medium` or `low`.
fn confidence(question: &SourceQuestion) -> Result<Option<&str>, ImportError> {
    match question.confidence.as_deref() {
        None => Ok(None),
        Some(found @ ("high" | "medium" | "low")) => Ok(Some(found)),
        Some(other) => Err(invalid(&format!(
            "question {}: confidence {other}",
            question.item_id
        ))),
    }
}

/// `seconds` in whole milliseconds; none when negative or beyond a day.
fn milliseconds(seconds: f64) -> Option<i32> {
    let ms = (seconds * 1000.0).round();
    if !(0.0..=MAX_MS).contains(&ms) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "checked above: from 0 to a day of milliseconds, whole"
    )]
    Some(ms as i32)
}

/// A refusal of the clue file for `reason`.
fn invalid(reason: &str) -> ImportError {
    ImportError::Invalid(format!("{CLUE_FILE}: {reason}"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{heard_key, milliseconds};

    #[test]
    fn the_same_question_has_one_key_whatever_its_id_and_key() {
        let first = json!({ "id": "a-q1", "prompt": "Where  is\nthe Shop?", "correct": "B",
                            "options": [{ "key": "A", "text": "near" }, { "key": "B", "asset_id": "p.png" }] });
        let copy = json!({ "id": "b-q7", "prompt": "where is the shop?", "correct": "A",
                           "options": [{ "key": "A", "text": "near" }, { "key": "B", "asset_id": "p.png" }] });
        assert_eq!(heard_key(&first), heard_key(&copy));
        let other = json!({ "id": "a-q2", "prompt": "Where is the shop?",
                            "options": [{ "text": "far" }, { "asset_id": "p.png" }] });
        assert_ne!(heard_key(&first), heard_key(&other));
    }

    #[test]
    fn seconds_become_whole_milliseconds_within_a_day() {
        assert_eq!(milliseconds(73.861), Some(73_861));
        assert_eq!(milliseconds(-0.5), None);
        assert_eq!(milliseconds(90_000.0), None);
    }
}
