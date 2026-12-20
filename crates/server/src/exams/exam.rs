//! One exam read from the database with its sections and items, answer key
//! included: the teacher's preview and the lesson room both use it.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{
    content::{Level, ReportedSkill, Skill, Status, Stimulus, from_text},
    item::Item,
    papers::{Paper, PaperMinutes, paper_for},
};
use crate::db;

/// An exam with every section and item, answer key included.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Exam {
    /// Exam id.
    pub id: i64,
    /// Title, as imported.
    pub title: String,
    /// Cambridge level.
    pub level: Level,
    /// Draft or published.
    pub status: Status,
    /// The year of the paper, when known.
    pub year: Option<i16>,
    /// The papers with their minutes, in Cambridge order.
    pub papers: Vec<PaperMinutes>,
    /// The sections in exam order.
    pub sections: Vec<Section>,
}

/// A part of the exam: one stimulus and its items.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Section {
    /// Section id.
    pub id: i64,
    /// Title, such as "Listening Part 2".
    pub title: String,
    /// The skill of the paper it belongs to.
    pub skill: Skill,
    /// The paper it is sat in.
    pub paper: Paper,
    /// The skill its marks are reported under, when not its paper's.
    pub reported_skill: Option<ReportedSkill>,
    /// What the items refer to.
    pub stimulus: Stimulus,
    /// The items in order.
    pub items: Vec<ExamItem>,
}

/// An item with its id, which answers refer to.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExamItem {
    /// Item id.
    pub id: i64,
    /// The question and its answer key.
    pub item: Item,
}

/// Exam `id` with its sections and items in order; `None` when it does not
/// exist.
///
/// # Errors
///
/// Fails when the database fails or a stored row no longer reads as the
/// content types.
pub async fn load_exam(pool: &PgPool, id: i64) -> Result<Option<Exam>, db::Error> {
    let Some(row) = sqlx::query!(
        "SELECT title, level, status, year FROM exams WHERE id = $1",
        id
    )
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };
    let level = from_text(&row.level)?;
    Ok(Some(Exam {
        id,
        title: row.title,
        level,
        status: from_text(&row.status)?,
        year: row.year,
        papers: load_papers(pool, Some(id))
            .await?
            .remove(&id)
            .unwrap_or_default(),
        sections: load_sections(pool, id, level).await?,
    }))
}

/// The papers with their minutes of exam `id`, or of every exam when
/// `None`, by exam id; each exam's papers in Cambridge order.
///
/// # Errors
///
/// Fails when the database fails or a stored paper is unknown.
pub async fn load_papers(
    pool: &PgPool,
    id: Option<i64>,
) -> Result<HashMap<i64, Vec<PaperMinutes>>, db::Error> {
    let rows = sqlx::query!(
        "SELECT exam_id, paper, minutes FROM exam_papers WHERE $1::bigint IS NULL OR exam_id = $1",
        id
    )
    .fetch_all(pool)
    .await?;
    let mut by_exam: HashMap<i64, BTreeMap<Paper, u16>> = HashMap::new();
    for row in rows {
        let minutes = u16::try_from(row.minutes).unwrap_or_default();
        by_exam
            .entry(row.exam_id)
            .or_default()
            .insert(from_text(&row.paper)?, minutes);
    }
    Ok(by_exam
        .into_iter()
        .map(|(exam, papers)| {
            let papers = papers
                .into_iter()
                .map(|(paper, minutes)| PaperMinutes { paper, minutes })
                .collect();
            (exam, papers)
        })
        .collect())
}

/// The sections of exam `id` with their items, in order; the items are
/// read for the exam's `level`.
async fn load_sections(pool: &PgPool, id: i64, level: Level) -> Result<Vec<Section>, db::Error> {
    let sections = sqlx::query!(
        "SELECT id, title, skill, reported_skill, stimulus
         FROM exam_sections WHERE exam_id = $1 ORDER BY position",
        id
    )
    .fetch_all(pool)
    .await?;
    let items = sqlx::query!(
        "SELECT i.id, i.section_id, i.content
         FROM exam_items i JOIN exam_sections s ON s.id = i.section_id
         WHERE s.exam_id = $1
         ORDER BY i.section_id, i.position",
        id
    )
    .fetch_all(pool)
    .await?;
    let mut by_section: HashMap<i64, Vec<ExamItem>> = HashMap::new();
    for row in items {
        let mut item: Item = serde_json::from_value(row.content)?;
        item.for_level(level);
        by_section
            .entry(row.section_id)
            .or_default()
            .push(ExamItem { id: row.id, item });
    }
    let sections = sections
        .into_iter()
        .map(|row| {
            let skill = from_text(&row.skill)?;
            Ok(Section {
                id: row.id,
                title: row.title,
                skill,
                paper: paper_for(level, skill),
                reported_skill: row.reported_skill.as_deref().map(from_text).transpose()?,
                stimulus: serde_json::from_value(row.stimulus)?,
                items: by_section.remove(&row.id).unwrap_or_default(),
            })
        })
        .collect::<Result<_, serde_json::Error>>()?;
    Ok(sections)
}
