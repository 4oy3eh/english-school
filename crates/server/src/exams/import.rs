//! Imports an exam exported by the previous Python version (or by
//! [`super::export`]): checks it and stores it as a draft with its pictures
//! and recordings.
//!
//! `server import-exam <file.json>` reads the files the exam refers to from
//! the `assets` folder next to the JSON file; an upload through the browser
//! ([`super::upload`]) gives them by name. Either way they are copied to the
//! assets directory as `<id>.<extension>`. The exam is stored in one
//! transaction; if a copy or the commit fails, the copied files are removed
//! again.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    io::Read,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};

use super::{
    clues::{StoredClues, read_clues, store_clues},
    content::{Level, ReportedSkill, Skill, Stimulus, to_text},
    item::Item,
    papers::{MinutesError, Paper, PaperMinutes, initial_minutes, papers_of},
};

/// File extensions an asset may have. SVG is left out: it can carry script
/// and the assets are served from the application's own origin.
const ASSET_EXTENSIONS: [&str; 9] = [
    "png", "jpg", "jpeg", "gif", "webp", "mp3", "m4a", "ogg", "wav",
];

/// The start of a Git LFS pointer: what a clone of the content repository
/// holds in place of a recording or a picture until `git lfs pull` runs.
const LFS_POINTER: &[u8] = b"version https://git-lfs.github.com/spec/";

/// An exam as the old version exports it; fields not listed are ignored
/// here (the status: an import is always a draft).
#[derive(Deserialize)]
struct SourceExam {
    id: String,
    title: String,
    level: Level,
    /// The year of the paper; when missing, read from the title or the id.
    #[serde(default)]
    year: Option<i16>,
    /// Minutes of the whole test, split across the papers by the official
    /// times when `paper_minutes` is missing.
    #[serde(default)]
    duration_minutes: Option<u16>,
    /// Minutes of each paper.
    #[serde(default)]
    paper_minutes: Option<BTreeMap<Paper, u16>>,
    sections: Vec<SourceSection>,
}

/// A section of [`SourceExam`]; the stimulus and the items are kept as
/// they are and checked separately.
#[derive(Deserialize)]
struct SourceSection {
    #[serde(default)]
    title: String,
    skill: Skill,
    #[serde(default)]
    reported_skill: Option<ReportedSkill>,
    stimulus: Value,
    items: Vec<Value>,
}

/// Where the files an exam refers to are found.
#[derive(Debug, Clone, Copy)]
pub enum AssetFiles<'a> {
    /// A folder holding them under their names (`server import-exam`).
    Folder(&'a Path),
    /// Uploaded files: the name the exam uses, and where the file is.
    Named(&'a BTreeMap<String, PathBuf>),
}

/// What an import stored.
#[derive(Debug)]
pub struct Imported {
    /// Id of the new exam.
    pub id: i64,
    /// Number of sections.
    pub sections: usize,
    /// Number of items.
    pub items: usize,
    /// Number of copied pictures and recordings.
    pub assets: usize,
    /// Listening items given clue times from the exam folder's
    /// `assets-src/listening-clues.json` ([`super::clues`]); 0 without one.
    pub clues: usize,
    /// Uploaded files the exam does not refer to, by name; always empty for
    /// a folder, which may hold the files of several exams.
    pub unused: Vec<String>,
}

/// Why an import was refused or failed.
#[derive(Debug)]
pub enum ImportError {
    /// A file could not be read or copied.
    File(PathBuf, std::io::Error),
    /// The file is not an exam in the expected format.
    Format(serde_json::Error),
    /// The exam is readable but wrong, for example an answer key that names
    /// no option or a missing picture.
    Invalid(String),
    /// An exam with this source id exists already.
    AlreadyImported(String),
    /// The database failed.
    Database(sqlx::Error),
}

impl fmt::Display for ImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path, error) => write!(formatter, "{}: {error}", path.display()),
            Self::Format(error) => write!(formatter, "not an exam file: {error}"),
            Self::Invalid(reason) => write!(formatter, "invalid exam: {reason}"),
            Self::AlreadyImported(id) => write!(formatter, "exam {id} is imported already"),
            Self::Database(error) => write!(formatter, "database: {error}"),
        }
    }
}

impl std::error::Error for ImportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File(_, error) => Some(error),
            Self::Format(error) => Some(error),
            Self::Database(error) => Some(error),
            Self::Invalid(_) | Self::AlreadyImported(_) => None,
        }
    }
}

impl From<sqlx::Error> for ImportError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

/// Imports the exam in `file` as a draft, with the files the exam refers
/// to from the `assets` folder next to it, and copies them into
/// `assets_dir`.
///
/// # Errors
///
/// Fails when `file` cannot be read, and as [`import_text`] does.
pub async fn import_exam(
    pool: &PgPool,
    file: &Path,
    assets_dir: &Path,
) -> Result<Imported, ImportError> {
    let mut transaction = pool.begin().await?;
    let staged = stage_exam(&mut transaction, file, assets_dir).await?;
    staged.commit(transaction).await
}

/// [`import_exam`] in `transaction`, for the caller to commit with what
/// else it writes. The clue file `assets-src/listening-clues.json` next to
/// `file`, when there is one, gives the Listening items their clue times
/// ([`super::clues`]).
///
/// # Errors
///
/// Fails when `file` cannot be read, as [`stage_text`] does, and when the
/// clue file is refused ([`super::clues::store_clues`]).
pub async fn stage_exam(
    transaction: &mut Transaction<'_, Postgres>,
    file: &Path,
    assets_dir: &Path,
) -> Result<Staged, ImportError> {
    let text = tokio::fs::read_to_string(file)
        .await
        .map_err(|error| ImportError::File(file.to_owned(), error))?;
    let folder = file.parent().unwrap_or(Path::new(".")).join("assets");
    let mut staged =
        stage_text(transaction, &text, AssetFiles::Folder(&folder), assets_dir).await?;
    let stored = match read_clues(file).await {
        Ok(Some(clues)) => store_clues(transaction, staged.imported.id, &clues).await,
        Ok(None) => Ok(StoredClues::default()),
        Err(error) => Err(error),
    };
    match stored {
        Ok(stored) => {
            staged.imported.clues = stored.items;
            Ok(staged)
        }
        Err(error) => {
            staged.discard().await;
            Err(error)
        }
    }
}

/// Imports the exam in `text` as a draft and copies the files it refers to
/// from `files` into `assets_dir`.
///
/// # Errors
///
/// As [`stage_text`]; fails when the commit fails, the copies removed.
pub async fn import_text(
    pool: &PgPool,
    text: &str,
    files: AssetFiles<'_>,
    assets_dir: &Path,
) -> Result<Imported, ImportError> {
    let mut transaction = pool.begin().await?;
    let staged = stage_text(&mut transaction, text, files, assets_dir).await?;
    staged.commit(transaction).await
}

/// An import stored in a transaction not yet committed, its files copied
/// already: [`Staged::commit`] keeps it, [`Staged::discard`] removes the
/// files when the caller rolls the transaction back.
#[must_use = "commit or discard it, or the copied files stay without their rows"]
pub struct Staged {
    /// What was stored.
    imported: Imported,
    /// The files copied into the assets directory.
    copies: Vec<Copy>,
}

impl Staged {
    /// What the import stored.
    #[must_use]
    pub const fn imported(&self) -> &Imported {
        &self.imported
    }

    /// Commits `transaction`; on a failure removes the copied files.
    ///
    /// # Errors
    ///
    /// Fails when the commit fails.
    pub async fn commit(
        self,
        transaction: Transaction<'_, Postgres>,
    ) -> Result<Imported, ImportError> {
        if let Err(error) = transaction.commit().await {
            remove_copies(&self.copies).await;
            return Err(error.into());
        }
        Ok(self.imported)
    }

    /// Removes the copied files: the caller rolls its transaction back.
    pub async fn discard(self) {
        remove_copies(&self.copies).await;
    }
}

/// Checks the exam in `text` and stores it as a draft in `transaction`,
/// copying the files it refers to from `files` into `assets_dir`, for the
/// caller to commit with what else it writes.
///
/// # Errors
///
/// Refuses a text that is not a valid exam, an asset that is missing or has
/// an extension outside [`ASSET_EXTENSIONS`], and an exam imported before;
/// fails when a file cannot be copied or the database fails.
pub async fn stage_text(
    transaction: &mut Transaction<'_, Postgres>,
    text: &str,
    files: AssetFiles<'_>,
    assets_dir: &Path,
) -> Result<Staged, ImportError> {
    let exam: SourceExam = serde_json::from_str(text).map_err(ImportError::Format)?;
    let names = check_exam(&exam)?;
    let minutes = exam_minutes(&exam)?;
    let assets = locate_assets(files, &names)?;

    let (id, version) = insert_exam(transaction, &exam).await?;
    insert_papers(transaction, id, &minutes).await?;
    let items = insert_sections(transaction, version, &exam.sections).await?;
    let copies = insert_assets(transaction, id, &assets, assets_dir).await?;
    copy_assets(&copies).await?;
    Ok(Staged {
        imported: Imported {
            id,
            sections: exam.sections.len(),
            items,
            assets: copies.len(),
            clues: 0,
            unused: unused_files(files, &names),
        },
        copies,
    })
}

/// The uploaded files whose names `names` does not hold.
fn unused_files(files: AssetFiles<'_>, names: &BTreeSet<String>) -> Vec<String> {
    match files {
        AssetFiles::Folder(_) => Vec::new(),
        AssetFiles::Named(uploaded) => (uploaded.keys())
            .filter(|name| !names.contains(*name))
            .cloned()
            .collect(),
    }
}

/// Checks every stimulus and item of `exam`; returns the asset names they
/// refer to.
fn check_exam(exam: &SourceExam) -> Result<BTreeSet<String>, ImportError> {
    if exam.id.trim().is_empty() || exam.title.trim().is_empty() {
        return Err(ImportError::Invalid(
            "the exam needs an id and a title".into(),
        ));
    }
    if exam.sections.is_empty() {
        return Err(ImportError::Invalid("the exam has no sections".into()));
    }
    let mut names = BTreeSet::new();
    for (index, section) in exam.sections.iter().enumerate() {
        let place = format!("section {} ({})", index + 1, section.title);
        let stimulus = Stimulus::deserialize(&section.stimulus)
            .map_err(|error| ImportError::Invalid(format!("{place}: {error}")))?;
        names.extend(stimulus.assets().into_iter().map(str::to_owned));
        let pool = stimulus.pool_keys();
        for (number, content) in section.items.iter().enumerate() {
            let invalid = |reason: &dyn fmt::Display| {
                ImportError::Invalid(format!("{place}, item {}: {reason}", number + 1))
            };
            let mut item = Item::deserialize(content).map_err(|error| invalid(&error))?;
            item.for_level(exam.level);
            item.check(&pool).map_err(|reason| invalid(&reason))?;
            names.extend(item.assets().into_iter().map(str::to_owned));
        }
    }
    Ok(names)
}

/// The year of `exam`: its `year`, else the first 19xx or 20xx standing
/// alone in the title, else in the id.
fn exam_year(exam: &SourceExam) -> Result<Option<i16>, ImportError> {
    match exam.year {
        Some(year) if (1900..=2099).contains(&year) => Ok(Some(year)),
        Some(year) => Err(ImportError::Invalid(format!(
            "year {year} is not from 1900 to 2099"
        ))),
        None => Ok(year_in(&exam.title).or_else(|| year_in(&exam.id))),
    }
}

/// The first four digits in `text` that start with 19 or 20 and have no
/// digit next to them.
fn year_in(text: &str) -> Option<i16> {
    let bytes = text.as_bytes();
    let digit = |index: usize| bytes.get(index).is_some_and(u8::is_ascii_digit);
    (0..bytes.len().saturating_sub(3)).find_map(|start| {
        let candidate = text.get(start..start + 4)?;
        let alone = (start == 0 || !digit(start - 1)) && !digit(start + 4);
        let century = candidate.starts_with("19") || candidate.starts_with("20");
        (alone && century && (start..start + 4).all(digit))
            .then(|| candidate.parse().ok())
            .flatten()
    })
}

/// The minutes of each paper of `exam`.
fn exam_minutes(exam: &SourceExam) -> Result<Vec<PaperMinutes>, ImportError> {
    let papers = papers_of(
        exam.level,
        exam.sections.iter().map(|section| section.skill),
    );
    initial_minutes(
        exam.level,
        &papers,
        exam.paper_minutes.as_ref(),
        exam.duration_minutes,
    )
    .map_err(|error| {
        ImportError::Invalid(
            match error {
                MinutesError::NoTotal => "a reasoning test needs duration_minutes",
                MinutesError::WrongPapers => "paper_minutes must name every paper of the exam",
                MinutesError::OutOfRange => "every paper takes 1 to 600 minutes",
            }
            .into(),
        )
    })
}

/// An asset of the imported exam: its name, extension and source file.
struct SourceAsset {
    name: String,
    extension: String,
    path: PathBuf,
}

/// The extension of an asset named `name`, lower case: `None` unless the
/// name is a plain file name (no folders) with an allowed extension.
pub(super) fn asset_extension(name: &str) -> Option<String> {
    let path = Path::new(name);
    if path.file_name().and_then(|file| file.to_str()) != Some(name) {
        return None;
    }
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|extension| ASSET_EXTENSIONS.contains(&extension.as_str()))
}

/// Finds each named asset in `files`. A name must be a plain file name (no
/// folders) with an allowed extension, and the file must exist.
fn locate_assets(
    files: AssetFiles<'_>,
    names: &BTreeSet<String>,
) -> Result<Vec<SourceAsset>, ImportError> {
    names
        .iter()
        .map(|name| {
            let Some(extension) = asset_extension(name) else {
                return Err(ImportError::Invalid(format!(
                    "asset {name}: not an allowed file name"
                )));
            };
            let path = match files {
                AssetFiles::Folder(dir) => Some(dir.join(name)).filter(|path| path.is_file()),
                AssetFiles::Named(uploaded) => uploaded.get(name).cloned(),
            };
            let Some(path) = path else {
                return Err(ImportError::Invalid(match files {
                    AssetFiles::Folder(dir) => {
                        format!("asset {name}: no such file in {}", dir.display())
                    }
                    AssetFiles::Named(_) => format!("asset {name}: the file was not chosen"),
                }));
            };
            refuse_lfs_pointer(name, &path)?;
            Ok(SourceAsset {
                name: name.clone(),
                extension,
                path,
            })
        })
        .collect()
}

/// Refuses the asset `name` at `path` when it is a Git LFS pointer, not
/// the file: stored, it would be a recording that never plays.
fn refuse_lfs_pointer(name: &str, path: &Path) -> Result<(), ImportError> {
    let mut start = [0; LFS_POINTER.len()];
    let read = std::fs::File::open(path).and_then(|mut file| file.read_exact(&mut start));
    match read {
        Ok(()) if start == LFS_POINTER => Err(ImportError::Invalid(format!(
            "asset {name}: a Git LFS pointer, not the file; run `git lfs pull` in the content folder"
        ))),
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => Ok(()),
        Err(error) => Err(ImportError::File(path.to_owned(), error)),
    }
}

/// Inserts the exam with its first version, a draft; returns the exam id
/// and the version id.
async fn insert_exam(
    transaction: &mut Transaction<'_, Postgres>,
    exam: &SourceExam,
) -> Result<(i64, i64), ImportError> {
    let level = to_text(&exam.level).map_err(ImportError::Format)?;
    let year = exam_year(exam)?;
    let inserted = sqlx::query_scalar!(
        "INSERT INTO exams (source_id) VALUES ($1) RETURNING id",
        exam.id.trim()
    )
    .fetch_one(&mut **transaction)
    .await;
    let id = match inserted {
        Ok(id) => id,
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Err(ImportError::AlreadyImported(exam.id.clone()));
        }
        Err(error) => return Err(error.into()),
    };
    let version = sqlx::query_scalar!(
        "INSERT INTO exam_versions (exam_id, number, title, level, year)
         VALUES ($1, 1, $2, $3, $4) RETURNING id",
        id,
        exam.title.trim(),
        level,
        year
    )
    .fetch_one(&mut **transaction)
    .await?;
    Ok((id, version))
}

/// Inserts the minutes of each paper.
async fn insert_papers(
    transaction: &mut Transaction<'_, Postgres>,
    exam_id: i64,
    minutes: &[PaperMinutes],
) -> Result<(), ImportError> {
    for each in minutes {
        let paper = to_text(&each.paper).map_err(ImportError::Format)?;
        sqlx::query!(
            "INSERT INTO exam_papers (exam_id, paper, minutes) VALUES ($1, $2, $3)",
            exam_id,
            paper,
            i16::try_from(each.minutes).unwrap_or(i16::MAX)
        )
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

/// Inserts the sections and their items of version `version` in order;
/// returns the number of items.
async fn insert_sections(
    transaction: &mut Transaction<'_, Postgres>,
    version: i64,
    sections: &[SourceSection],
) -> Result<usize, ImportError> {
    let mut items = 0;
    for (position, section) in (0_i32..).zip(sections) {
        let skill = to_text(&section.skill).map_err(ImportError::Format)?;
        let reported_skill = (section.reported_skill.as_ref())
            .map(to_text)
            .transpose()
            .map_err(ImportError::Format)?;
        let section_id = sqlx::query_scalar!(
            "INSERT INTO exam_sections (version_id, position, title, skill, reported_skill, stimulus)
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
            version,
            position,
            section.title.trim(),
            skill,
            reported_skill,
            section.stimulus
        )
        .fetch_one(&mut **transaction)
        .await?;
        for (item_position, content) in (0_i32..).zip(&section.items) {
            sqlx::query!(
                "INSERT INTO exam_items (section_id, position, content) VALUES ($1, $2, $3)",
                section_id,
                item_position,
                content
            )
            .execute(&mut **transaction)
            .await?;
        }
        items += section.items.len();
    }
    Ok(items)
}

/// A file to copy: from the import folder (or another exam's file) to the
/// assets directory.
pub(super) struct Copy {
    /// The file to copy.
    pub(super) from: PathBuf,
    /// Where it goes.
    pub(super) to: PathBuf,
}

/// Inserts one row per asset; returns where each file goes.
async fn insert_assets(
    transaction: &mut Transaction<'_, Postgres>,
    exam_id: i64,
    assets: &[SourceAsset],
    assets_dir: &Path,
) -> Result<Vec<Copy>, ImportError> {
    let mut copies = Vec::with_capacity(assets.len());
    for asset in assets {
        let id = sqlx::query_scalar!(
            "INSERT INTO exam_assets (exam_id, name, extension) VALUES ($1, $2, $3) RETURNING id",
            exam_id,
            asset.name,
            asset.extension
        )
        .fetch_one(&mut **transaction)
        .await?;
        copies.push(Copy {
            from: asset.path.clone(),
            to: assets_dir.join(format!("{id}.{}", asset.extension)),
        });
    }
    Ok(copies)
}

/// Copies every file; on a failure removes the files copied so far.
pub(super) async fn copy_assets(copies: &[Copy]) -> Result<(), ImportError> {
    for (index, copy) in copies.iter().enumerate() {
        if let Err(error) = copy_one(copy).await {
            remove_copies(&copies[..index]).await;
            return Err(ImportError::File(copy.from.clone(), error));
        }
    }
    Ok(())
}

/// Copies one file, creating the assets directory when it is missing.
async fn copy_one(copy: &Copy) -> std::io::Result<()> {
    if let Some(dir) = copy.to.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    tokio::fs::copy(&copy.from, &copy.to).await?;
    Ok(())
}

/// Removes copied files after a failed import; a file that cannot be
/// removed is logged, the import's own error is what the caller reports.
pub(super) async fn remove_copies(copies: &[Copy]) {
    for copy in copies {
        if let Err(error) = tokio::fs::remove_file(&copy.to).await {
            tracing::warn!(%error, path = %copy.to.display(), "import: cannot remove a copied asset");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SourceExam, check_exam, exam_year, year_in};
    use serde_json::json;

    fn exam(
        items: &serde_json::Value,
        stimulus: &serde_json::Value,
    ) -> Result<SourceExam, serde_json::Error> {
        serde_json::from_value(json!({
            "id": "t1", "title": "Test", "level": "A2_KEY",
            "sections": [{ "title": "Part 1", "skill": "reading", "stimulus": stimulus, "items": items }]
        }))
    }

    #[test]
    fn collects_the_assets_of_stimulus_and_items() -> Result<(), serde_json::Error> {
        let items = json!([{
            "item_type": "single_choice", "prompt": "Which?", "correct": "B",
            "options": [
                { "kind": "image", "key": "A", "asset_id": "a.png" },
                { "kind": "image", "key": "B", "asset_id": "b.png" }
            ]
        }]);
        let stimulus = json!({ "kind": "audio_asset", "asset_id": "talk.mp3", "preview_asset_id": "intro.mp3" });
        let names = check_exam(&exam(&items, &stimulus)?).map_err(serde::de::Error::custom)?;
        assert_eq!(
            names.into_iter().collect::<Vec<_>>(),
            ["a.png", "b.png", "intro.mp3", "talk.mp3"]
        );
        Ok(())
    }

    #[test]
    fn refuses_a_key_that_names_no_option() -> Result<(), serde_json::Error> {
        let items = json!([{
            "item_type": "single_choice", "prompt": "Which?", "correct": "C",
            "options": [{ "kind": "text", "key": "A", "text": "a" }, { "kind": "text", "key": "B", "text": "b" }]
        }]);
        let stimulus = json!({ "kind": "passage_text", "text": "Read." });
        assert!(check_exam(&exam(&items, &stimulus)?).is_err());
        Ok(())
    }

    #[test]
    fn refuses_an_unknown_item_type() -> Result<(), serde_json::Error> {
        let items = json!([{ "item_type": "essay", "prompt": "Write." }]);
        let stimulus = json!({ "kind": "passage_text", "text": "Read." });
        assert!(check_exam(&exam(&items, &stimulus)?).is_err());
        Ok(())
    }

    #[test]
    fn collects_the_pictures_of_every_item_type() -> Result<(), serde_json::Error> {
        let items = json!([
            { "item_type": "colour_task", "prompt": "Colour.", "asset_id": "scene.png" },
            { "item_type": "mark_toggle", "prompt": "1 - 1", "image": "row.png", "correct": true },
            { "item_type": "gap_fill", "prompt": "It is ___.", "image": "cat.png", "accepted": ["a cat"] }
        ]);
        let stimulus = json!({ "kind": "passage_text", "text": "Read." });
        let names = check_exam(&exam(&items, &stimulus)?).map_err(serde::de::Error::custom)?;
        assert_eq!(
            names.into_iter().collect::<Vec<_>>(),
            ["cat.png", "row.png", "scene.png"]
        );
        Ok(())
    }

    #[test]
    fn the_year_comes_from_the_file_the_title_or_the_id() -> Result<(), serde_json::Error> {
        assert_eq!(year_in("A2 Key for Schools 2022 — Sample Test"), Some(2022));
        assert_eq!(year_in("b1-2019"), Some(2019));
        assert_eq!(year_in("Test 12022 and 2101"), None);
        assert_eq!(year_in("Movers (Vol. 2)"), None);
        let mut exam = exam(
            &json!([]),
            &json!({ "kind": "passage_text", "text": "Read." }),
        )?;
        exam.title = "Flyers 2018".into();
        assert_eq!(exam_year(&exam).ok(), Some(Some(2018)));
        exam.year = Some(2020);
        assert_eq!(exam_year(&exam).ok(), Some(Some(2020)));
        exam.year = Some(20);
        assert!(exam_year(&exam).is_err());
        Ok(())
    }

    #[test]
    fn refuses_matching_without_a_pool() -> Result<(), serde_json::Error> {
        let items = json!([{ "item_type": "matching", "prompt": "Who?", "correct": "A" }]);
        let stimulus = json!({ "kind": "passage_text", "text": "Read." });
        assert!(check_exam(&exam(&items, &stimulus)?).is_err());
        Ok(())
    }
}
