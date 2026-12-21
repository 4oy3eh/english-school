//! One version of an exam read from the database with its sections and
//! items, answer key included, and what stops it from being published: the
//! teacher's preview, the editor and the lesson room use it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::{
    content::{Level, ReportedSkill, Skill, Status, Stimulus, VersionState, from_text},
    item::Item,
    papers::{Paper, PaperMinutes, paper_for, papers_of, with_minutes},
};
use crate::db;

/// A version of an exam with every section and item, answer key included.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Exam {
    /// Exam id.
    pub id: i64,
    /// Number of this version: 1, 2, ... in the order they were made.
    pub version: i32,
    /// Where this version stands.
    pub state: VersionState,
    /// Whether students can get the exam: one of its versions is published.
    pub status: Status,
    /// Title.
    pub title: String,
    /// Cambridge level.
    pub level: Level,
    /// The year of the paper, when known.
    pub year: Option<i16>,
    /// The papers with their minutes, in Cambridge order.
    pub papers: Vec<PaperMinutes>,
    /// The sections in exam order.
    pub sections: Vec<Section>,
    /// What must be fixed before this version is published; empty when it
    /// may be.
    pub problems: Vec<Problem>,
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
    /// The items keep the order the stimulus numbers them in; only a
    /// section of standalone questions may reorder them.
    pub fixed_order: bool,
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

/// Something that stops a version from being published, with where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Problem {
    /// The section it is in; none for the exam as a whole.
    pub section: Option<i64>,
    /// The item it is in; none for the section's stimulus or the exam.
    pub item: Option<i64>,
    /// What is wrong, in English.
    pub reason: String,
}

/// Which version of an exam to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// The newest one: the draft when there is one. The teacher's preview
    /// and the editor show it.
    Current,
    /// The published one, which students get.
    Published,
}

/// Version `which` of exam `id`; `None` when the exam does not exist or
/// has no such version.
///
/// # Errors
///
/// Fails when the database fails or a stored row no longer reads as the
/// content types.
pub async fn load_exam(
    connection: &mut PgConnection,
    id: i64,
    which: Which,
) -> Result<Option<Exam>, db::Error> {
    let Some(row) = sqlx::query!(
        r#"SELECT v.id, v.number, v.title, v.level, v.year, v.state,
                  EXISTS (SELECT 1 FROM exam_versions p
                          WHERE p.exam_id = v.exam_id AND p.state = 'published') AS "published!"
           FROM exam_versions v
           WHERE v.exam_id = $1 AND (NOT $2 OR v.state = 'published')
           ORDER BY v.number DESC LIMIT 1"#,
        id,
        which == Which::Published
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(None);
    };
    let level = from_text(&row.level)?;
    let sections = load_sections(connection, row.id, level).await?;
    let stored = stored_minutes(connection, Some(id))
        .await?
        .remove(&id)
        .unwrap_or_default();
    let papers = papers_of(level, sections.iter().map(|section| section.skill));
    let problems = problems(&sections, &exam_files(connection, id).await?);
    Ok(Some(Exam {
        id,
        version: row.number,
        state: from_text(&row.state)?,
        status: if row.published {
            Status::Published
        } else {
            Status::Draft
        },
        title: row.title,
        level,
        year: row.year,
        papers: with_minutes(level, &papers, &stored),
        sections,
        problems,
    }))
}

/// The stored minutes of each paper of exam `id`, or of every exam when
/// `None`, by exam id.
///
/// # Errors
///
/// Fails when the database fails or a stored paper is unknown.
pub async fn stored_minutes(
    connection: &mut PgConnection,
    id: Option<i64>,
) -> Result<HashMap<i64, BTreeMap<Paper, u16>>, db::Error> {
    let rows = sqlx::query!(
        "SELECT exam_id, paper, minutes FROM exam_papers WHERE $1::bigint IS NULL OR exam_id = $1",
        id
    )
    .fetch_all(connection)
    .await?;
    let mut by_exam: HashMap<i64, BTreeMap<Paper, u16>> = HashMap::new();
    for row in rows {
        let minutes = u16::try_from(row.minutes).unwrap_or_default();
        by_exam
            .entry(row.exam_id)
            .or_default()
            .insert(from_text(&row.paper)?, minutes);
    }
    Ok(by_exam)
}

/// The names of the pictures and recordings of exam `id`.
async fn exam_files(
    connection: &mut PgConnection,
    id: i64,
) -> Result<BTreeSet<String>, sqlx::Error> {
    let names = sqlx::query_scalar!("SELECT name FROM exam_assets WHERE exam_id = $1", id)
        .fetch_all(connection)
        .await?;
    Ok(names.into_iter().collect())
}

/// The sections of version `version` with their items, in order; the items
/// are read for the exam's `level`.
///
/// # Errors
///
/// Fails when the database fails or a stored row no longer reads as the
/// content types.
pub async fn load_sections(
    connection: &mut PgConnection,
    version: i64,
    level: Level,
) -> Result<Vec<Section>, db::Error> {
    let sections = sqlx::query!(
        "SELECT id, title, skill, reported_skill, stimulus
         FROM exam_sections WHERE version_id = $1 ORDER BY position",
        version
    )
    .fetch_all(&mut *connection)
    .await?;
    let items = sqlx::query!(
        "SELECT i.id, i.section_id, i.content
         FROM exam_items i JOIN exam_sections s ON s.id = i.section_id
         WHERE s.version_id = $1
         ORDER BY i.section_id, i.position",
        version
    )
    .fetch_all(connection)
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
            let stimulus: Stimulus = serde_json::from_value(row.stimulus)?;
            Ok(Section {
                id: row.id,
                title: row.title,
                skill,
                paper: paper_for(level, skill),
                reported_skill: row.reported_skill.as_deref().map(from_text).transpose()?,
                fixed_order: stimulus.fixes_item_order(),
                stimulus,
                items: by_section.remove(&row.id).unwrap_or_default(),
            })
        })
        .collect::<Result<_, serde_json::Error>>()?;
    Ok(sections)
}

/// What stops `sections` from being published: no sections, a broken
/// answer key or limit, a picture or recording that is not one of `files`.
fn problems(sections: &[Section], files: &BTreeSet<String>) -> Vec<Problem> {
    let mut problems = Vec::new();
    if sections.is_empty() {
        problems.push(Problem {
            section: None,
            item: None,
            reason: "the exam has no sections".into(),
        });
    }
    let missing = |names: Vec<&str>| {
        (names.into_iter())
            .find(|name| !files.contains(*name))
            .map(|name| format!("{name} is not a file of this exam"))
    };
    for section in sections {
        if let Some(reason) = missing(section.stimulus.assets()) {
            problems.push(Problem {
                section: Some(section.id),
                item: None,
                reason,
            });
        }
        let pool = section.stimulus.pool_keys();
        for each in &section.items {
            let reason = (each.item.check(&pool).err()).or_else(|| missing(each.item.assets()));
            problems.extend(reason.map(|reason| Problem {
                section: Some(section.id),
                item: Some(each.id),
                reason,
            }));
        }
    }
    problems
}
