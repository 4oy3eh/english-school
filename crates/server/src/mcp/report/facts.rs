//! The pieces of a report's data: the time allotted and used, each paper's
//! minutes and marks, the mistakes, the Writing marks and Claude Code's
//! flags with their evidence.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::Serialize;
use sqlx::PgConnection;

use crate::{
    attempts::{
        ledger::{Attempts, times},
        time::Time,
    },
    exams::{ExamItem, Section, item::Item},
    integrity::reviews::{ClaudeFlag, Confidence, Sign},
    mcp::shared::{fenced, wire_name},
    results::{
        feedback_prompt::{answer_words, key_words, question},
        work::{Choice, Work, WorkMark},
    },
};

/// A minute in milliseconds.
const MINUTE_MS: i64 = 60_000;

/// When each item was first and last answered, in ms since the epoch.
pub type Answered = HashMap<i64, (i64, i64)>;

/// The time of the attempt.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportTime {
    /// Minutes allotted: the test's (cut by its close time), the student's
    /// extra minutes and the minutes given.
    pub allotted: i64,
    /// Minutes from the start to the last stop; none while it runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<i64>,
    /// `submitted`, `time_up` or `not_stopped`.
    pub ending: String,
}

/// One paper of the attempt: the sections whose titles start alike, such
/// as "Reading Part 1" to "Reading Part 5", in the order each first comes.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PaperRow {
    /// The paper, such as "Reading".
    pub paper: String,
    /// Minutes from its first answer to its last; none without answers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minutes: Option<f64>,
    /// Questions answered.
    pub answered: u32,
    /// Questions left blank.
    pub blank: u32,
    /// Marks that count.
    pub awarded: f64,
    /// Marks the key gave.
    pub by_key: f64,
    /// Full marks.
    pub max: f64,
    /// Questions the teacher marked by hand.
    pub by_teacher: u32,
    /// The teacher set the paper to nothing over the key's marks: an
    /// annulled paper.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub zeroed_by_teacher: bool,
}

/// An answer that got less than full marks.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Mistake {
    /// Where it is, such as "Reading Part 3, question 2".
    pub place: String,
    /// The item's type, such as `gap_fill`.
    pub item_type: String,
    /// The question, shortened.
    pub question: String,
    /// The student's answer as words; a typed one fenced.
    pub answer: String,
    /// The key as words; empty for what a person marks.
    pub key: String,
    /// Marks that count.
    pub awarded: f64,
    /// Full marks.
    pub max: f64,
    /// The teacher set the mark by hand.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_teacher: bool,
}

/// A Writing task marked by subscales.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WritingNote {
    /// Where it is, such as "Writing Part 1".
    pub place: String,
    /// Marks that count; none while unmarked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub awarded: Option<f64>,
    /// Full marks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// Each subscale: its name, top mark and the mark that counts (the
    /// teacher's over the AI's).
    pub subscales: Vec<SubscaleMark>,
    /// The AI examiner's notes for the teacher, in English.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai_feedback: Option<String>,
}

/// A subscale's mark.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SubscaleMark {
    /// Its name, such as `content`.
    pub name: String,
    /// Its top mark.
    pub max: u8,
    /// The mark that counts; none while unmarked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<u8>,
}

/// A current flag of your own integrity review, with its evidence.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ClaudeNote {
    /// The sign.
    pub sign: Sign,
    /// `low`, `medium` or `high`.
    pub confidence: Confidence,
    /// The part; none for the whole attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// What was seen.
    pub evidence: String,
    /// Raised while the attempt's time still ran.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub during_test: bool,
}

impl ClaudeNote {
    /// The notes of `flags`, strongest first as they are read.
    #[must_use]
    pub fn all(flags: &[ClaudeFlag]) -> Vec<Self> {
        (flags.iter())
            .map(|flag| Self {
                sign: flag.sign,
                confidence: flag.confidence,
                part: flag.part.clone(),
                evidence: flag.evidence.clone(),
                during_test: flag.during_test,
            })
            .collect()
    }
}

/// The time of `attempt`, whose work is `work`.
pub async fn time(
    connection: &mut PgConnection,
    attempt: i64,
    work: &Work,
) -> Result<ReportTime, sqlx::Error> {
    let plan = sqlx::query!(
        r#"SELECT (extract(epoch FROM t.started_at) * 1000)::bigint AS "started_ms!",
                  t.minutes, s.extra_minutes,
                  (extract(epoch FROM a.closes_at) * 1000)::bigint AS closes_ms,
                  (SELECT coalesce(sum(e.minutes), 0) FROM attempt_time_events e
                   WHERE e.attempt_id = t.id AND e.kind = 'grant')::bigint AS "granted!"
           FROM exam_attempts t
           JOIN assignments a ON a.id = t.assignment_id
           JOIN assignment_students s
               ON s.assignment_id = t.assignment_id AND s.student_id = t.student_id
           WHERE t.id = $1"#,
        attempt
    )
    .fetch_one(&mut *connection)
    .await?;
    let started = plan.started_ms;
    let first_end = (started + i64::from(plan.minutes) * MINUTE_MS).min(
        plan.closes_ms
            .map_or(i64::MAX, |closes| closes.max(started)),
    );
    let allotted_ms =
        first_end - started + (i64::from(plan.extra_minutes) + plan.granted) * MINUTE_MS;
    let stop = match times(connection, Attempts::One(attempt))
        .await?
        .0
        .remove(&attempt)
    {
        Some(Time::Stopped { at_ms, .. }) if work.marked => Some(at_ms),
        _ => None,
    };
    Ok(ReportTime {
        allotted: rounded_minutes(allotted_ms),
        used: stop.map(|at_ms| rounded_minutes(at_ms - started)),
        ending: match (&work.time, stop) {
            (crate::attempts::time::AttemptTime::Finished { ending }, Some(_)) => wire_name(ending),
            _ => "not_stopped".to_owned(),
        },
    })
}

/// `ms` in whole minutes, rounded.
fn rounded_minutes(ms: i64) -> i64 {
    (ms + MINUTE_MS / 2).div_euclid(MINUTE_MS)
}

/// When each item of `attempt` was first and last answered.
pub async fn answered(
    connection: &mut PgConnection,
    attempt: i64,
) -> Result<Answered, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT item_id,
                  (extract(epoch FROM first_answered_at) * 1000)::bigint AS "first_ms!",
                  (extract(epoch FROM answered_at) * 1000)::bigint AS "last_ms!"
           FROM attempt_answers WHERE attempt_id = $1"#,
        attempt
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| (row.item_id, (row.first_ms, row.last_ms)))
        .collect())
}

/// The answers of `work` by item.
pub fn texts(work: &Work) -> HashMap<i64, &str> {
    (work.answers.iter())
        .map(|answer| (answer.item_id, answer.answer.as_str()))
        .collect()
}

/// The paper of a section titled `title`: the title before " Part" or a
/// dash, or the whole title.
fn paper_of(title: &str) -> &str {
    [" Part", " –", " -"]
        .iter()
        .find_map(|mark| title.split_once(mark).map(|(paper, _)| paper.trim()))
        .unwrap_or_else(|| title.trim())
}

/// Each counted item of `work` with its section, place and mark, in exam
/// order.
fn counted(work: &Work) -> Vec<(&Section, String, &ExamItem, &WorkMark)> {
    let mut items = Vec::new();
    for section in &work.sections {
        for (number, item) in (1_usize..).zip(&section.items) {
            let Some(mark) = work.marks.iter().find(|mark| mark.item_id == item.id) else {
                continue;
            };
            if matches!(mark.choice, None | Some(Choice::Counts)) {
                let place = format!("{}, question {number}", section.title);
                items.push((section, place, item, mark));
            }
        }
    }
    items
}

/// The papers of `work` in exam order, with the answers' `answered` times
/// and the `texts`.
pub fn papers(work: &Work, answered: &Answered, texts: &HashMap<i64, &str>) -> Vec<PaperRow> {
    let mut papers: Vec<(PaperRow, Option<(i64, i64)>)> = Vec::new();
    for (section, _, item, mark) in counted(work) {
        let name = paper_of(&section.title);
        let index =
            (papers.iter().position(|(paper, _)| paper.paper == name)).unwrap_or_else(|| {
                papers.push((empty_paper(name), None));
                papers.len() - 1
            });
        let Some((paper, span)) = papers.get_mut(index) else {
            continue;
        };
        let blank = texts
            .get(&item.id)
            .is_none_or(|text| text.trim().is_empty());
        paper.answered += u32::from(!blank);
        paper.blank += u32::from(blank);
        paper.awarded += mark.awarded.unwrap_or(0.0);
        paper.by_key += mark.by_key.unwrap_or(0.0);
        paper.max += mark.max;
        paper.by_teacher += u32::from(mark.by_teacher);
        if let Some(&(first, last)) = answered.get(&item.id) {
            *span = Some(span.map_or((first, last), |(a, b)| (a.min(first), b.max(last))));
        }
    }
    (papers.into_iter())
        .map(|(mut paper, span)| {
            paper.minutes = span.map(|(first, last)| tenths_of_minutes(last - first));
            paper.zeroed_by_teacher =
                paper.by_teacher > 0 && paper.awarded.abs() < f64::EPSILON && paper.by_key > 0.0;
            paper
        })
        .collect()
}

/// A paper named `name` with nothing counted yet.
fn empty_paper(name: &str) -> PaperRow {
    PaperRow {
        paper: name.to_owned(),
        minutes: None,
        answered: 0,
        blank: 0,
        awarded: 0.0,
        by_key: 0.0,
        max: 0.0,
        by_teacher: 0,
        zeroed_by_teacher: false,
    }
}

/// `ms` in minutes, rounded to tenths.
fn tenths_of_minutes(ms: i64) -> f64 {
    f64::from(i32::try_from((ms + 3_000).div_euclid(6_000)).unwrap_or(i32::MAX)) / 10.0
}

/// The answered items of `work` with less than full marks, but Writing,
/// each answer from `texts`, a typed one fenced with `fence`.
pub fn mistakes(work: &Work, texts: &HashMap<i64, &str>, fence: &str) -> Vec<Mistake> {
    let mut mistakes = Vec::new();
    for (_, place, item, mark) in counted(work) {
        let text = texts.get(&item.id).copied().unwrap_or_default();
        let Some(awarded) = mark.awarded else {
            continue;
        };
        let full = awarded + f64::EPSILON >= mark.max;
        if full || text.trim().is_empty() || matches!(item.item, Item::OpenWriting { .. }) {
            continue;
        }
        let words = answer_words(&item.item, text);
        let typed = matches!(
            item.item,
            Item::GapFill { .. } | Item::Matching { .. } | Item::KeyWordTransformation { .. }
        );
        mistakes.push(Mistake {
            place,
            item_type: item_type(&item.item),
            question: question(&item.item),
            answer: if typed { fenced(fence, &words) } else { words },
            key: key_words(&item.item),
            awarded,
            max: mark.max,
            by_teacher: mark.by_teacher,
        });
    }
    mistakes
}

/// The type of `item`, such as `gap_fill`.
fn item_type(item: &Item) -> String {
    serde_json::to_value(item)
        .ok()
        .and_then(|json| json["item_type"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The Writing tasks of `work` marked by subscales.
pub fn writing(work: &Work) -> Vec<WritingNote> {
    (work.writing.iter())
        .map(|task| {
            let mark = work.marks.iter().find(|mark| mark.item_id == task.item_id);
            let place = (work.sections.iter())
                .find(|section| section.items.iter().any(|item| item.id == task.item_id))
                .map_or_else(String::new, |section| section.title.clone());
            WritingNote {
                place,
                awarded: mark.and_then(|mark| mark.awarded),
                max: mark.map(|mark| mark.max),
                subscales: (task.subscales.iter())
                    .map(|subscale| SubscaleMark {
                        name: subscale.name.clone(),
                        max: subscale.max,
                        mark: subscale.by_teacher.or(subscale.by_ai),
                    })
                    .collect(),
                ai_feedback: task.feedback.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{paper_of, rounded_minutes};

    #[test]
    fn a_paper_is_the_title_before_its_part() {
        assert_eq!(paper_of("Reading Part 3"), "Reading");
        assert_eq!(paper_of("Reading Part 1 – Question 3"), "Reading");
        assert_eq!(paper_of("Listening – Gaps"), "Listening");
        assert_eq!(paper_of(" Reasoning "), "Reasoning");
    }

    #[test]
    fn minutes_are_rounded() {
        assert_eq!(rounded_minutes(89_999), 1);
        assert_eq!(rounded_minutes(90_000), 2);
        assert_eq!(rounded_minutes(0), 0);
    }
}
