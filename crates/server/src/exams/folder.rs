//! The content folder (step 2.2a): the private content repository, with
//! one folder per exam in its `exams/`, each holding the exam's `.json`
//! and the `assets/` folder next to it. A teacher sees its exams on the bank
//! page and imports one by its folder's name, without picking files; the
//! exam becomes a draft through [`super::import::import_exam`] (domain
//! rule 1).
//!
//! The folder is a school setting (`school_settings.content_folder`); none
//! set means [`DEFAULT_FOLDER`], next to the code in development. A folder
//! is imported only when its name is one the listing gives, so no path
//! sent by the browser ever leaves the content folder.

use std::{
    io,
    path::{Path, PathBuf},
};

use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    content::Level,
    import::import_exam,
    internal_error,
    upload::{ImportedExam, UploadRefused, import_refused, refused},
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db, login,
};

/// The content folder when none is set: the private content repository
/// cloned next to this one, relative to the server's working directory.
pub const DEFAULT_FOLDER: &str = "../english-school-content";

/// The folder of the exams inside the content folder.
const EXAMS_DIR: &str = "exams";

/// Largest exam file the listing reads, in bytes, as an upload's limit.
const EXAM_FILE_LIMIT: u64 = 5 << 20;

/// Longest folder a teacher may set, in characters (the column's check).
const PATH_LIMIT: usize = 1000;

/// The content folder's routes.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_content_folder, set_content_folder))
        .routes(routes!(import_from_content_folder))
}

/// The content folder and the exams in it.
#[derive(Serialize, ToSchema)]
struct ContentFolder {
    /// The folder, made absolute against the server's working directory.
    path: String,
    /// Whether no folder is set and the default is used.
    is_default: bool,
    /// Whether the folder has an `exams` folder.
    found: bool,
    /// Its exams, by folder name.
    exams: Vec<ContentExam>,
    /// Folders in `exams` that hold no readable exam, with the reason.
    unreadable: Vec<UnreadableFolder>,
}

/// An exam in the content folder.
#[derive(Serialize, ToSchema)]
struct ContentExam {
    /// Its folder inside `exams`: the name an import gives.
    folder: String,
    /// The exam's title.
    title: String,
    /// The exam's level.
    level: Level,
    /// Whether an exam with its id is in the bank already.
    imported: bool,
}

/// A folder in `exams` that holds no readable exam.
#[derive(Serialize, ToSchema)]
struct UnreadableFolder {
    /// Its name.
    folder: String,
    /// What is wrong, in English: no `.json` file, several, or not an exam.
    reason: String,
}

/// The content folder to use.
#[derive(Deserialize, ToSchema)]
struct ContentFolderSetting {
    /// A folder on the server's computer; empty or missing for the default.
    #[serde(default)]
    path: Option<String>,
}

/// The exam to import from the content folder.
#[derive(Deserialize, ToSchema)]
struct ContentImport {
    /// Its folder, as the listing names it.
    folder: String,
}

/// The first fields of an exam file, enough to list it.
#[derive(Deserialize)]
struct ExamHeader {
    id: String,
    title: String,
    level: Level,
}

/// An exam the listing found, before the bank is asked about it.
struct FolderExam {
    folder: String,
    header: ExamHeader,
}

/// What a content folder holds on disk.
#[derive(Default)]
struct Scan {
    found: bool,
    exams: Vec<FolderExam>,
    unreadable: Vec<UnreadableFolder>,
}

/// The content folder and its exams.
#[utoipa::path(
    get,
    path = "/api/exams/content-folder",
    tag = TAG,
    responses(
        (status = OK, description = "The folder and its exams", body = ContentFolder),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn get_content_folder(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<ContentFolder>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let setting = folder_setting(&state)
        .await
        .map_err(|error| internal_error("read the content folder", &error))?;
    describe(&state, setting).await.map(Json)
}

/// Sets the content folder; an empty path goes back to the default.
#[utoipa::path(
    put,
    path = "/api/exams/content-folder",
    tag = TAG,
    request_body = ContentFolderSetting,
    responses(
        (status = OK, description = "The folder set, and its exams", body = ContentFolder),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = UNPROCESSABLE_ENTITY, description = "A path over 1000 characters"),
    ),
)]
async fn set_content_folder(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(setting): Json<ContentFolderSetting>,
) -> Result<Json<ContentFolder>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let path = setting
        .path
        .map(|path| path.trim().to_owned())
        .filter(|path| !path.is_empty());
    if path
        .as_ref()
        .is_some_and(|path| path.chars().count() > PATH_LIMIT)
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    sqlx::query!("UPDATE school_settings SET content_folder = $1", path)
        .execute(&state.pool)
        .await
        .map_err(|error| internal_error("save the content folder", &error))?;
    tracing::info!(folder = path.as_deref(), "content folder set");
    describe(&state, path).await.map(Json)
}

/// Imports the exam in one folder of the content folder as a draft.
#[utoipa::path(
    post,
    path = "/api/exams/content-folder/import",
    tag = TAG,
    request_body = ContentImport,
    responses(
        (status = CREATED, description = "The exam is a draft", body = ImportedExam),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such folder in the content folder's exams", body = UploadRefused),
        (status = CONFLICT, description = "An exam with this id is imported already", body = UploadRefused),
        (status = UNPROCESSABLE_ENTITY, description = "No single exam file, not a valid exam, or a file it refers to is missing", body = UploadRefused),
    ),
)]
async fn import_from_content_folder(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(request): Json<ContentImport>,
) -> Result<(StatusCode, Json<ImportedExam>), Response> {
    let teacher =
        (login::require(&auth, Role::Teacher).await).map_err(IntoResponse::into_response)?;
    let failed = |error: &dyn std::fmt::Display| {
        internal_error("import from the content folder", error).into_response()
    };
    let file = match find_exam(&state, &request.folder).await {
        Ok(Lookup::Found(file)) => file,
        Ok(Lookup::NotListed(_)) => {
            return Err(refused(
                StatusCode::NOT_FOUND,
                format!("no folder {} in the content folder's exams", request.folder),
            ));
        }
        Ok(Lookup::NoExam(reason)) => {
            return Err(refused(StatusCode::UNPROCESSABLE_ENTITY, reason));
        }
        Err(error) => return Err(failed(&*error)),
    };
    let imported = import_exam(&state.pool, &file, &state.assets_dir)
        .await
        .map_err(|error| import_refused(&error))?;
    tracing::info!(
        exam = imported.id,
        teacher = teacher.id,
        folder = request.folder,
        "exam imported from the content folder"
    );
    Ok((StatusCode::CREATED, Json(imported.into())))
}

/// The folder the school set, if any.
async fn folder_setting(state: &AppState) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!("SELECT content_folder FROM school_settings")
        .fetch_one(&state.pool)
        .await
}

/// The content folder of `setting`: the one set, else [`DEFAULT_FOLDER`].
fn folder_path(setting: Option<&str>) -> PathBuf {
    PathBuf::from(setting.unwrap_or(DEFAULT_FOLDER))
}

/// The content folder of `setting` with its exams, each said to be in the
/// bank or not.
async fn describe(state: &AppState, setting: Option<String>) -> Result<ContentFolder, StatusCode> {
    let root = folder_path(setting.as_deref());
    let path = std::path::absolute(&root)
        .unwrap_or_else(|_| root.clone())
        .display()
        .to_string();
    let scan = tokio::task::spawn_blocking(move || scan(&root))
        .await
        .map_err(|error| internal_error("read the content folder", &error))?
        .map_err(|error| internal_error("read the content folder", &error))?;
    let ids: Vec<String> = (scan.exams.iter())
        .map(|exam| exam.header.id.trim().to_owned())
        .collect();
    let known = sqlx::query_scalar!(
        "SELECT source_id FROM exams WHERE source_id = ANY($1)",
        &ids
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("read the content folder", &error))?;
    let exams = (scan.exams.into_iter())
        .map(|exam| ContentExam {
            imported: known.contains(&exam.header.id.trim().to_owned()),
            folder: exam.folder,
            title: exam.header.title,
            level: exam.header.level,
        })
        .collect();
    Ok(ContentFolder {
        path,
        is_default: setting.is_none(),
        found: scan.found,
        exams,
        unreadable: scan.unreadable,
    })
}

/// Reads the exams in `root`'s `exams` folder, by folder name; a missing
/// folder is not found. Folders whose name starts with a dot are skipped.
///
/// # Errors
///
/// Fails when the folder exists but cannot be read.
fn scan(root: &Path) -> io::Result<Scan> {
    let Some(folders) = exam_folders(root)? else {
        return Ok(Scan::default());
    };
    let mut scan = Scan {
        found: true,
        ..Scan::default()
    };
    for (folder, path) in folders {
        match exam_file(&path).and_then(|file| read_header(&file)) {
            Ok(header) => scan.exams.push(FolderExam { folder, header }),
            Err(reason) => scan.unreadable.push(UnreadableFolder { folder, reason }),
        }
    }
    Ok(scan)
}

/// The folders in `root`'s `exams` folder by name, sorted; `None` when it
/// does not exist.
fn exam_folders(root: &Path) -> io::Result<Option<Vec<(String, PathBuf)>>> {
    let entries = match std::fs::read_dir(root.join(EXAMS_DIR)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut folders = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !name.starts_with('.') && entry.file_type()?.is_dir() {
            folders.push((name, entry.path()));
        }
    }
    folders.sort();
    Ok(Some(folders))
}

/// Where the exam of a folder of the content folder is.
#[derive(Debug)]
pub enum Lookup {
    /// Its exam file.
    Found(PathBuf),
    /// No folder of that name is listed; the listed folders whose exam is
    /// not in the bank yet.
    NotListed(Vec<String>),
    /// The folder holds no single exam file: why.
    NoExam(String),
}

/// The exam file of folder `name` of the school's content folder, found
/// only when the listing gives that name, so no path leaves the folder.
///
/// # Errors
///
/// Fails when the database fails or the folder cannot be read.
pub async fn find_exam(state: &AppState, name: &str) -> Result<Lookup, db::Error> {
    let root = folder_path(folder_setting(state).await?.as_deref());
    let wanted = name.to_owned();
    let (lookup, scan) = tokio::task::spawn_blocking(move || -> io::Result<_> {
        let folders = exam_folders(&root)?.unwrap_or_default();
        match folders.into_iter().find(|(folder, _)| *folder == wanted) {
            Some((_, path)) => Ok((
                Some(exam_file(&path).map_or_else(Lookup::NoExam, Lookup::Found)),
                None,
            )),
            None => Ok((None, Some(scan(&root)?))),
        }
    })
    .await??;
    if let Some(lookup) = lookup {
        return Ok(lookup);
    }
    let exams = scan.map_or_else(Vec::new, |scan| scan.exams);
    let ids: Vec<String> = (exams.iter())
        .map(|exam| exam.header.id.trim().to_owned())
        .collect();
    let known = sqlx::query_scalar!(
        "SELECT source_id FROM exams WHERE source_id = ANY($1)",
        &ids
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Lookup::NotListed(
        (exams.into_iter())
            .filter(|exam| !known.contains(&exam.header.id.trim().to_owned()))
            .map(|exam| exam.folder)
            .collect(),
    ))
}

/// The one `.json` file directly in `folder`.
fn exam_file(folder: &Path) -> Result<PathBuf, String> {
    let entries = std::fs::read_dir(folder).map_err(|error| error.to_string())?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        let json =
            (path.extension()).is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
        if json && path.is_file() {
            files.push(path);
        }
    }
    match files.as_slice() {
        [file] => Ok(file.clone()),
        [] => Err("no .json file in the folder".to_owned()),
        _ => Err("more than one .json file in the folder".to_owned()),
    }
}

/// The id, title and level of the exam in `file`.
fn read_header(file: &Path) -> Result<ExamHeader, String> {
    let size = std::fs::metadata(file)
        .map_err(|error| error.to_string())?
        .len();
    if size > EXAM_FILE_LIMIT {
        return Err("the exam file is over 5 MB".to_owned());
    }
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| format!("not an exam file: {error}"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{exam_file, scan};

    /// Writes `files` (path, text) under `root`.
    fn write(root: &Path, files: &[(&str, &str)]) -> std::io::Result<()> {
        for (path, text) in files {
            let path = root.join(path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(path, text)?;
        }
        Ok(())
    }

    #[test]
    fn a_missing_folder_is_not_found() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        let found = scan(&root.path().join("nowhere"))?;
        assert!(!found.found);
        assert!(found.exams.is_empty());
        Ok(())
    }

    #[test]
    fn each_folder_gives_its_one_exam_file_or_a_reason() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        write(
            root.path(),
            &[
                (
                    "exams/b-two/b.json",
                    r#"{"id":"b","title":"B","level":"B1_PRELIMINARY"}"#,
                ),
                (
                    "exams/a-one/a.JSON",
                    r#"{"id":"a","title":"A","level":"A2_KEY"}"#,
                ),
                ("exams/c-none/notes.txt", "no exam"),
                ("exams/d-two/one.json", "{}"),
                ("exams/d-two/two.json", "{}"),
                ("exams/e-broken/e.json", r#"{"id":"e"}"#),
                (
                    "exams/.hidden/h.json",
                    r#"{"id":"h","title":"H","level":"A2_KEY"}"#,
                ),
                ("exams/loose.json", "{}"),
            ],
        )?;
        let found = scan(root.path())?;
        assert!(found.found);
        let exams: Vec<(&str, &str)> = (found.exams.iter())
            .map(|exam| (exam.folder.as_str(), exam.header.id.as_str()))
            .collect();
        assert_eq!(exams, [("a-one", "a"), ("b-two", "b")]);
        let unreadable: Vec<&str> = (found.unreadable.iter())
            .map(|folder| folder.folder.as_str())
            .collect();
        assert_eq!(unreadable, ["c-none", "d-two", "e-broken"]);
        assert!(
            exam_file(&root.path().join("exams/d-two"))
                .is_err_and(|reason| reason.contains("more than one"))
        );
        Ok(())
    }
}
