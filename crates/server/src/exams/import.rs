//! `server import-exam <file.json>`: reads an exam exported by the previous
//! Python version, checks it, and stores it as a draft with its pictures and
//! recordings.
//!
//! The files the exam refers to are read from the `assets` folder next to the
//! JSON file and copied to the assets directory as `<id>.<extension>`. The
//! exam is stored in one transaction; if a copy or the commit fails, the
//! copied files are removed again.

use std::{
    collections::BTreeSet,
    fmt,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};

use super::content::{Item, Level, Skill, Stimulus, to_text};

/// File extensions an asset may have. SVG is left out: it can carry script
/// and the assets are served from the application's own origin.
const ASSET_EXTENSIONS: [&str; 9] = [
    "png", "jpg", "jpeg", "gif", "webp", "mp3", "m4a", "ogg", "wav",
];

/// An exam as the old version exports it; fields not listed are ignored
/// here (the status: an import is always a draft).
#[derive(Deserialize)]
struct SourceExam {
    id: String,
    title: String,
    level: Level,
    sections: Vec<SourceSection>,
}

/// A section of [`SourceExam`]; the stimulus and the items are kept as
/// they are and checked separately.
#[derive(Deserialize)]
struct SourceSection {
    #[serde(default)]
    title: String,
    skill: Skill,
    stimulus: Value,
    items: Vec<Value>,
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

/// Imports the exam in `file` as a draft and copies its assets into
/// `assets_dir`.
///
/// # Errors
///
/// Refuses a file that is not a valid exam, an asset that is missing or has
/// an extension outside [`ASSET_EXTENSIONS`], and an exam imported before;
/// fails when a file cannot be read or copied, or the database fails.
pub async fn import_exam(
    pool: &PgPool,
    file: &Path,
    assets_dir: &Path,
) -> Result<Imported, ImportError> {
    let text = tokio::fs::read_to_string(file)
        .await
        .map_err(|error| ImportError::File(file.to_owned(), error))?;
    let exam: SourceExam = serde_json::from_str(&text).map_err(ImportError::Format)?;
    let names = check_exam(&exam)?;
    let source_dir = file.parent().unwrap_or(Path::new(".")).join("assets");
    let assets = locate_assets(&source_dir, &names)?;

    let mut transaction = pool.begin().await?;
    let id = insert_exam(&mut transaction, &exam).await?;
    let items = insert_sections(&mut transaction, id, &exam.sections).await?;
    let copies = insert_assets(&mut transaction, id, &assets, assets_dir).await?;
    copy_assets(&copies).await?;
    if let Err(error) = transaction.commit().await {
        remove_copies(&copies).await;
        return Err(error.into());
    }
    Ok(Imported {
        id,
        sections: exam.sections.len(),
        items,
        assets: copies.len(),
    })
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
        names.extend(stimulus_assets(&stimulus));
        let pool = match &stimulus {
            Stimulus::MatchingPool { options, .. } => {
                options.iter().map(|option| option.key.as_str()).collect()
            }
            _ => Vec::new(),
        };
        for (number, content) in section.items.iter().enumerate() {
            let item = Item::parse(content).map_err(|error| {
                ImportError::Invalid(format!("{place}, item {}: {error}", number + 1))
            })?;
            check_item(&item, &pool).map_err(|reason| {
                ImportError::Invalid(format!("{place}, item {}: {reason}", number + 1))
            })?;
            names.extend(item_assets(&item));
        }
    }
    Ok(names)
}

/// Checks the answer key of one item against its options; `pool` holds
/// the keys of the section's matching pool.
fn check_item(item: &Item, pool: &[&str]) -> Result<(), String> {
    match item {
        Item::SingleChoice {
            options, correct, ..
        } => {
            if options.len() < 2 {
                return Err("a single-choice item needs at least two options".into());
            }
            if !options.iter().any(|option| option.key() == correct) {
                return Err(format!("the answer key {correct} names no option"));
            }
        }
        Item::GapFill { accepted, .. } => {
            if accepted.iter().all(|answer| answer.trim().is_empty()) {
                return Err("a gap-fill item needs an accepted answer".into());
            }
        }
        Item::Matching { correct, .. } => {
            if !pool.contains(&correct.as_str()) {
                return Err(format!(
                    "the answer key {correct} is not an option of the section's matching pool"
                ));
            }
        }
        Item::Unsupported { .. } => {}
    }
    Ok(())
}

/// Asset names a stimulus refers to.
fn stimulus_assets(stimulus: &Stimulus) -> Vec<String> {
    match stimulus {
        Stimulus::PassageText { images, .. } | Stimulus::GappedText { images, .. } => {
            images.clone()
        }
        Stimulus::AudioAsset {
            asset_id,
            preview_asset_id,
            images,
        } => images
            .iter()
            .chain([asset_id])
            .chain(preview_asset_id)
            .cloned()
            .collect(),
        Stimulus::ImageSet { asset_ids } => asset_ids.clone(),
        Stimulus::MatchingPool {
            options, images, ..
        } => images
            .iter()
            .chain(options.iter().filter_map(|option| option.image.as_ref()))
            .cloned()
            .collect(),
    }
}

/// Asset names an item refers to.
fn item_assets(item: &Item) -> Vec<String> {
    match item {
        Item::SingleChoice { image, options, .. } => image
            .iter()
            .cloned()
            .chain(options.iter().filter_map(|option| match option {
                super::content::ChoiceOption::Image { asset_id, .. } => Some(asset_id.clone()),
                super::content::ChoiceOption::Text { .. } => None,
            }))
            .collect(),
        Item::GapFill { .. } | Item::Matching { .. } | Item::Unsupported { .. } => Vec::new(),
    }
}

/// An asset of the imported exam: its name, extension and source file.
struct SourceAsset {
    name: String,
    extension: String,
    path: PathBuf,
}

/// Finds each named asset in `dir`. A name must be a plain file name (no
/// folders) with an allowed extension, and the file must exist.
fn locate_assets(dir: &Path, names: &BTreeSet<String>) -> Result<Vec<SourceAsset>, ImportError> {
    names
        .iter()
        .map(|name| {
            let plain = Path::new(name).file_name().and_then(|file| file.to_str()) == Some(name);
            let extension = Path::new(name)
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase)
                .filter(|extension| ASSET_EXTENSIONS.contains(&extension.as_str()));
            let (true, Some(extension)) = (plain, extension) else {
                return Err(ImportError::Invalid(format!(
                    "asset {name}: not an allowed file name"
                )));
            };
            let path = dir.join(name);
            if !path.is_file() {
                return Err(ImportError::Invalid(format!(
                    "asset {name}: no such file in {}",
                    dir.display()
                )));
            }
            Ok(SourceAsset {
                name: name.clone(),
                extension,
                path,
            })
        })
        .collect()
}

/// Inserts the exam row as a draft; returns its id.
async fn insert_exam(
    transaction: &mut Transaction<'_, Postgres>,
    exam: &SourceExam,
) -> Result<i64, ImportError> {
    let level = to_text(&exam.level).map_err(ImportError::Format)?;
    let inserted = sqlx::query_scalar!(
        "INSERT INTO exams (source_id, title, level) VALUES ($1, $2, $3) RETURNING id",
        exam.id.trim(),
        exam.title.trim(),
        level
    )
    .fetch_one(&mut **transaction)
    .await;
    match inserted {
        Ok(id) => Ok(id),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            Err(ImportError::AlreadyImported(exam.id.clone()))
        }
        Err(error) => Err(error.into()),
    }
}

/// Inserts the sections and their items in order; returns the number of
/// items.
async fn insert_sections(
    transaction: &mut Transaction<'_, Postgres>,
    exam_id: i64,
    sections: &[SourceSection],
) -> Result<usize, ImportError> {
    let mut items = 0;
    for (position, section) in (0_i32..).zip(sections) {
        let skill = to_text(&section.skill).map_err(ImportError::Format)?;
        let section_id = sqlx::query_scalar!(
            "INSERT INTO exam_sections (exam_id, position, title, skill, stimulus)
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
            exam_id,
            position,
            section.title.trim(),
            skill,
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

/// A file to copy: from the import folder to the assets directory.
struct Copy {
    from: PathBuf,
    to: PathBuf,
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
async fn copy_assets(copies: &[Copy]) -> Result<(), ImportError> {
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
async fn remove_copies(copies: &[Copy]) {
    for copy in copies {
        if let Err(error) = tokio::fs::remove_file(&copy.to).await {
            tracing::warn!(%error, path = %copy.to.display(), "import: cannot remove a copied asset");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SourceExam, check_exam};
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
    fn refuses_matching_without_a_pool() -> Result<(), serde_json::Error> {
        let items = json!([{ "item_type": "matching", "prompt": "Who?", "correct": "A" }]);
        let stimulus = json!({ "kind": "passage_text", "text": "Read." });
        assert!(check_exam(&exam(&items, &stimulus)?).is_err());
        Ok(())
    }
}
