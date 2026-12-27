//! `find_exam_parts`: the sections of the bank's published exams that fit
//! a level, a skill, a part and topic words, for a lesson or a new exam
//! made of parts (`compose_exam_draft`). Only published versions: what a
//! test or a lesson can run, and what a teacher approved.

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::shared::{ToolResult, app_address, exam_link, failed, like_escaped, wire_name};
use crate::{
    AppState,
    exams::{
        content::{Level, Skill, from_text},
        papers::paper_for,
    },
};

/// The most sections one answer lists.
const MAX_PARTS: usize = 30;

/// The input of `find_exam_parts`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// A level, such as `B2_FIRST`, or its first part, such as `B2` or `A2`
    /// (Key and Flyers).
    pub level: Option<String>,
    /// `reading`, `listening`, `writing`, or `use_of_english`.
    pub skill: Option<String>,
    /// Words of the section's title, such as `Part 2`.
    pub part: Option<String>,
    /// Topic words: a section fits when any of them is in its title, its
    /// text or its questions; the most matched come first.
    #[serde(default)]
    pub topic: Vec<String>,
}

/// The answer of `find_exam_parts`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The sections that fit, the most topic words first, then by exam.
    pub parts: Vec<Part>,
    /// How many more fit than are listed: narrow the search.
    #[serde(skip_serializing_if = "is_zero")]
    pub more: usize,
}

/// A section of a published exam.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Part {
    /// The exam; `create_test` and `open_lesson` take it whole.
    pub exam_id: i64,
    /// Its title.
    pub exam: String,
    /// Its level.
    pub level: String,
    /// The section, as `compose_exam_draft` takes it.
    pub section_id: i64,
    /// Its title, such as "Listening Part 2".
    pub title: String,
    /// Its skill.
    pub skill: String,
    /// The paper it is sat in.
    pub paper: String,
    /// What the questions refer to, such as `audio` or `passage_text`.
    pub stimulus: String,
    /// How many questions it has.
    pub questions: i64,
    /// The topic words it contains.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub matched: Vec<String>,
    /// The teacher's page of the exam.
    pub link: String,
}

/// Whether `count` is zero.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
const fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// A section as read, with its text in lower case for the topic words.
struct Row {
    exam_id: i64,
    exam: String,
    level: String,
    id: i64,
    title: String,
    skill: String,
    stimulus: String,
    questions: i64,
    text: String,
}

/// Finds the parts of `params`.
///
/// # Errors
///
/// The message for the model: a skill that is not one, or the server's
/// failure.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let skill = checked_skill(params.skill.as_deref())?;
    let level = (params.level.as_deref()).map(|level| level.trim().to_uppercase());
    // `B2` names `B2_FIRST`: the level's name up to its first `_`.
    let level_prefix = (level.as_deref()).map(|level| format!("{}\\_%", like_escaped(level)));
    let part = (params.part.as_deref()).map(|part| format!("%{}%", like_escaped(part.trim())));
    let topic: Vec<String> = (params.topic.iter())
        .map(|word| word.trim().to_lowercase())
        .filter(|word| !word.is_empty())
        .collect();
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT v.exam_id, v.title AS exam, v.level, s.id, s.title, s.skill,
                  coalesce(s.stimulus->>'kind', '') AS "stimulus!",
                  (SELECT count(*) FROM exam_items i WHERE i.section_id = s.id) AS "questions!",
                  lower(s.title || ' ' || s.stimulus::text || ' ' ||
                        coalesce((SELECT string_agg(i.content::text, ' ') FROM exam_items i
                                  WHERE i.section_id = s.id), '')) AS "text!"
           FROM exam_versions v JOIN exam_sections s ON s.version_id = v.id
           WHERE v.state = 'published'
             AND ($1::text IS NULL OR v.level = $1 OR v.level LIKE $4)
             AND ($2::text IS NULL OR s.skill = $2 OR s.reported_skill = $2)
             AND ($3::text IS NULL OR s.title ILIKE $3)
           ORDER BY lower(v.title), v.exam_id, s.position"#,
        level,
        skill,
        part,
        level_prefix
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| failed("find exam parts", &error))?;
    let app = app_address(state);
    let mut parts = Vec::new();
    for row in rows {
        parts.extend(part_of(row, &topic, &app)?);
    }
    // Stable: the exam order stays among sections with as many matches.
    parts.sort_by_key(|part| std::cmp::Reverse(part.matched.len()));
    let more = parts.len().saturating_sub(MAX_PARTS);
    parts.truncate(MAX_PARTS);
    Ok(Json(Answer { parts, more }))
}

/// `skill` in lower case, refused when it is not one.
fn checked_skill(skill: Option<&str>) -> Result<Option<String>, String> {
    let skill = skill.map(|skill| skill.trim().to_lowercase());
    if let Some(skill) = &skill
        && !matches!(
            skill.as_str(),
            "reading" | "listening" | "writing" | "use_of_english"
        )
    {
        return Err(format!(
            "`skill` {skill:?} is not one: `reading`, `listening`, `writing` or `use_of_english`"
        ));
    }
    Ok(skill)
}

/// `row` as a part, `None` when topic words are given and it has none.
fn part_of(row: Row, topic: &[String], app: &str) -> Result<Option<Part>, String> {
    let matched: Vec<String> = (topic.iter())
        .filter(|word| row.text.contains(word.as_str()))
        .cloned()
        .collect();
    if !topic.is_empty() && matched.is_empty() {
        return Ok(None);
    }
    let paper = from_text::<Level>(&row.level)
        .and_then(|level| Ok(paper_for(level, from_text::<Skill>(&row.skill)?)))
        .map_err(|error| failed("read an exam's level", &error))?;
    Ok(Some(Part {
        exam_id: row.exam_id,
        exam: row.exam,
        level: row.level,
        section_id: row.id,
        title: row.title,
        skill: row.skill,
        paper: wire_name(&paper),
        stimulus: row.stimulus,
        questions: row.questions,
        matched,
        link: exam_link(app, row.exam_id),
    }))
}
