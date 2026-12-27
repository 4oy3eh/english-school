//! A new exam made of copies of sections of the bank's published exams
//! (`compose_exam_draft` of the MCP server): its only version is a draft,
//! which a teacher previews and publishes (domain rule 1).
//!
//! Each section is copied with its items, their `lineage` kept as "Copy
//! exam" keeps it, so approved explanations follow the items. A file
//! belongs to one exam, so the files the copied sections name are copied
//! into the new exam; two sources with a file of the same name get it
//! numbered (`sign-2.png`), and the copied stimulus and items name the new
//! one. The files are written before the commit: the caller commits or
//! discards ([`Composed`]).

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, btree_map::Entry},
    path::Path,
};

use serde_json::Value;
use sqlx::PgConnection;

use super::{
    content::{Level, to_text},
    exam::{Exam, Which, load_exam},
    files::free_name,
    import::{Copy, copy_assets, remove_copies},
};
use crate::db;

/// The most sections of one composed exam.
pub const MAX_SECTIONS: usize = 40;

/// What a new exam is made of.
#[derive(Debug, Clone, Copy)]
pub struct Composition<'fields> {
    /// Its title.
    pub title: &'fields str,
    /// Its level; every section comes from an exam of this level.
    pub level: Level,
    /// The sections of published versions, in the new order.
    pub sections: &'fields [i64],
}

/// A composed exam stored in the caller's transaction, with its files
/// copied: [`Composed::discard`] them when the transaction is not
/// committed.
#[must_use = "discard the files when the transaction does not commit"]
pub struct Composed {
    /// The new exam's id.
    pub exam_id: i64,
    /// Files copied.
    pub files: usize,
    /// The files copied, removed by `discard`.
    copies: Vec<Copy>,
}

impl Composed {
    /// Removes the files copied, after the transaction was rolled back.
    pub async fn discard(self) {
        remove_copies(&self.copies).await;
    }
}

/// Why a composition was refused or failed.
#[derive(Debug)]
pub enum ComposeError {
    /// A section that cannot be taken, in words.
    Refused(String),
    /// The database or a file failed.
    Failed(db::Error),
}

impl From<sqlx::Error> for ComposeError {
    fn from(error: sqlx::Error) -> Self {
        Self::Failed(error.into())
    }
}

impl From<serde_json::Error> for ComposeError {
    fn from(error: serde_json::Error) -> Self {
        Self::Failed(error.into())
    }
}

impl From<db::Error> for ComposeError {
    fn from(error: db::Error) -> Self {
        Self::Failed(error)
    }
}

/// Stores `composition` as a new exam with a draft, in the caller's
/// transaction, and copies its files into `assets_dir`.
///
/// # Errors
///
/// [`ComposeError::Refused`] for no sections, too many, one given twice,
/// one not in a published version or of another level; otherwise the
/// database or a file failed. Nothing is left on disk then.
pub async fn stage_composed(
    connection: &mut PgConnection,
    composition: Composition<'_>,
    assets_dir: &Path,
) -> Result<Composed, ComposeError> {
    let sources = sources(connection, composition).await?;
    let exam_id = sqlx::query_scalar!(
        "INSERT INTO exams (source_id)
         VALUES ('composed-' || to_char(clock_timestamp(), 'YYYYMMDD-HH24MISS-US'))
         RETURNING id"
    )
    .fetch_one(&mut *connection)
    .await?;
    let draft = sqlx::query_scalar!(
        "INSERT INTO exam_versions (exam_id, number, title, level) VALUES ($1, 1, $2, $3)
         RETURNING id",
        exam_id,
        composition.title.trim(),
        to_text(&composition.level)?
    )
    .fetch_one(&mut *connection)
    .await?;
    let mut files = Files::new(exam_id, assets_dir);
    for (position, (section, exam)) in sources.iter().enumerate() {
        let renames = files.take(connection, exam, *section).await?;
        copy_section(connection, (*section, draft, position), &renames).await?;
    }
    copy_assets(&files.copies)
        .await
        .map_err(|error| ComposeError::Failed(Box::new(error)))?;
    Ok(Composed {
        exam_id,
        files: files.copies.len(),
        copies: files.copies,
    })
}

/// Each section of `composition` with the published exam it is in.
async fn sources(
    connection: &mut PgConnection,
    composition: Composition<'_>,
) -> Result<Vec<(i64, Exam)>, ComposeError> {
    let wanted = composition.sections;
    checked_ids(wanted)?;
    let rows = sqlx::query!(
        "SELECT s.id, v.exam_id, v.state FROM exam_sections s
         JOIN exam_versions v ON v.id = s.version_id WHERE s.id = ANY($1)",
        wanted
    )
    .fetch_all(&mut *connection)
    .await?;
    let found: HashMap<i64, (i64, String)> = (rows.into_iter())
        .map(|row| (row.id, (row.exam_id, row.state)))
        .collect();
    let mut exams: BTreeMap<i64, Exam> = BTreeMap::new();
    let mut sources = Vec::with_capacity(wanted.len());
    for section in wanted {
        let exam_id = match found.get(section) {
            Some((exam, state)) if state == "published" => *exam,
            Some((exam, _)) => return Err(not_published(*section, *exam)),
            None => {
                return Err(ComposeError::Refused(format!(
                    "no section has id {section}"
                )));
            }
        };
        let exam = match exams.entry(exam_id) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => {
                let exam = load_exam(connection, exam_id, Which::Published).await?;
                new.insert(exam.ok_or_else(|| not_published(*section, exam_id))?)
            }
        };
        if exam.level != composition.level {
            return Err(ComposeError::Refused(format!(
                "section {section} is of exam {exam_id} at {}, not {}: take sections of one level",
                to_text(&exam.level)?,
                to_text(&composition.level)?
            )));
        }
        sources.push((*section, exam.clone()));
    }
    Ok(sources)
}

/// Refuses no sections, too many, or one given twice.
fn checked_ids(wanted: &[i64]) -> Result<(), ComposeError> {
    if wanted.is_empty() || wanted.len() > MAX_SECTIONS {
        return Err(ComposeError::Refused(format!(
            "give 1 to {MAX_SECTIONS} sections"
        )));
    }
    if wanted.iter().collect::<BTreeSet<_>>().len() != wanted.len() {
        return Err(ComposeError::Refused("a section is given twice".into()));
    }
    Ok(())
}

/// The refusal of `section` of exam `exam`, which is not published.
fn not_published(section: i64, exam: i64) -> ComposeError {
    ComposeError::Refused(format!(
        "section {section} is in a draft or an old version of exam {exam}: take the sections \
         `find_exam_parts` gives"
    ))
}

/// The files of the new exam: their names, and those of the sources they
/// were copied from.
struct Files<'dir> {
    /// The new exam.
    exam_id: i64,
    /// Where the files are.
    assets_dir: &'dir Path,
    /// The names taken in the new exam.
    taken: BTreeSet<String>,
    /// The new name of each file copied, by source exam and old name.
    copied: HashMap<(i64, String), String>,
    /// The files to copy.
    copies: Vec<Copy>,
}

impl<'dir> Files<'dir> {
    /// No files yet in exam `exam_id`.
    fn new(exam_id: i64, assets_dir: &'dir Path) -> Self {
        Self {
            exam_id,
            assets_dir,
            taken: BTreeSet::new(),
            copied: HashMap::new(),
            copies: Vec::new(),
        }
    }

    /// Copies the files section `section` of `exam` names that are not
    /// copied yet; the old names that changed, with the new ones.
    async fn take(
        &mut self,
        connection: &mut PgConnection,
        exam: &Exam,
        section: i64,
    ) -> Result<HashMap<String, String>, sqlx::Error> {
        let Some(found) = exam.sections.iter().find(|each| each.id == section) else {
            return Ok(HashMap::new());
        };
        let names: BTreeSet<&str> = (found.stimulus.assets().into_iter())
            .chain(found.items.iter().flat_map(|each| each.item.assets()))
            .collect();
        let mut renames = HashMap::new();
        for name in names {
            let key = (exam.id, name.to_owned());
            let new_name = match self.copied.get(&key) {
                Some(new_name) => Some(new_name.clone()),
                None => self.copy(connection, exam.id, name).await?,
            };
            if let Some(new_name) = new_name.filter(|new_name| new_name != name) {
                renames.insert(name.to_owned(), new_name);
            }
        }
        Ok(renames)
    }

    /// Copies file `name` of exam `from`; its new name, `None` when the
    /// source has no such file (the draft lists it as a problem).
    async fn copy(
        &mut self,
        connection: &mut PgConnection,
        from: i64,
        name: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        let Some(asset) = sqlx::query!(
            "SELECT id, extension FROM exam_assets WHERE exam_id = $1 AND name = $2",
            from,
            name
        )
        .fetch_optional(&mut *connection)
        .await?
        else {
            return Ok(None);
        };
        let new_name = free_name(name, &self.taken);
        let copy = sqlx::query_scalar!(
            "INSERT INTO exam_assets (exam_id, name, extension) VALUES ($1, $2, $3) RETURNING id",
            self.exam_id,
            new_name,
            asset.extension
        )
        .fetch_one(connection)
        .await?;
        self.copies.push(Copy {
            from: (self.assets_dir).join(format!("{}.{}", asset.id, asset.extension)),
            to: (self.assets_dir).join(format!("{copy}.{}", asset.extension)),
        });
        self.taken.insert(new_name.clone());
        self.copied
            .insert((from, name.to_owned()), new_name.clone());
        Ok(Some(new_name))
    }
}

/// Copies section `section` with its items into `draft` at `position`,
/// the files named as `renames` says.
async fn copy_section(
    connection: &mut PgConnection,
    (section, draft, position): (i64, i64, usize),
    renames: &HashMap<String, String>,
) -> Result<(), ComposeError> {
    let stored = sqlx::query!(
        "SELECT title, skill, reported_skill, stimulus FROM exam_sections WHERE id = $1",
        section
    )
    .fetch_one(&mut *connection)
    .await?;
    let copy = sqlx::query_scalar!(
        "INSERT INTO exam_sections (version_id, position, title, skill, reported_skill, stimulus)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
        draft,
        i32::try_from(position).unwrap_or(i32::MAX),
        stored.title,
        stored.skill,
        stored.reported_skill,
        renamed(stored.stimulus, renames)
    )
    .fetch_one(&mut *connection)
    .await?;
    let items = sqlx::query!(
        r#"SELECT position, content, COALESCE(lineage, id) AS "lineage!"
           FROM exam_items WHERE section_id = $1 ORDER BY position"#,
        section
    )
    .fetch_all(&mut *connection)
    .await?;
    for item in items {
        sqlx::query!(
            "INSERT INTO exam_items (section_id, position, content, lineage)
             VALUES ($1, $2, $3, $4)",
            copy,
            item.position,
            renamed(item.content, renames),
            item.lineage
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// `value` with every string that is an old name of `renames` replaced by
/// the new one: the names of files in a stimulus or an item.
fn renamed(value: Value, renames: &HashMap<String, String>) -> Value {
    if renames.is_empty() {
        return value;
    }
    match value {
        Value::String(text) => Value::String(renames.get(&text).cloned().unwrap_or(text)),
        Value::Array(values) => Value::Array(
            values
                .into_iter()
                .map(|each| renamed(each, renames))
                .collect(),
        ),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, each)| (key, renamed(each, renames)))
                .collect(),
        ),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::renamed;

    #[test]
    fn a_renamed_file_is_renamed_wherever_it_is_named() {
        let renames = HashMap::from([("sign.png".to_owned(), "sign-2.png".to_owned())]);
        let stimulus = json!({ "kind": "passage_text", "text": "sign.png is a word here too",
                               "images": ["sign.png", "map.png"] });
        assert_eq!(
            renamed(stimulus, &renames),
            json!({ "kind": "passage_text", "text": "sign.png is a word here too",
                    "images": ["sign-2.png", "map.png"] })
        );
    }
}
