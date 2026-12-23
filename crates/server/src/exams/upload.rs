//! `POST /api/exams/import`: a teacher uploads an exam file and the pictures
//! and recordings it refers to, and the exam is stored as a draft through
//! [`super::import::import_text`].
//!
//! Every file is written in chunks to a temporary folder inside the assets
//! directory, on the disk the copies go to, and the folder is removed
//! whatever the outcome. A file over [`FILE_LIMIT`] and a request over
//! [`UPLOAD_LIMIT`] are refused with `413`. The server never unpacks an
//! archive: the files come one by one, under the names the exam uses.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use axum::{
    Json,
    extract::{
        DefaultBodyLimit, Multipart, State,
        multipart::{Field, MultipartError},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use tempfile::TempDir;
use tokio::io::AsyncWriteExt;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    import::{AssetFiles, ImportError, Imported, import_text},
    internal_error,
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    login,
};

/// Largest picture or recording, in bytes; the previous version's limit.
pub const FILE_LIMIT: usize = 50 << 20;

/// Largest import request, in bytes: every file and the form around them.
pub const UPLOAD_LIMIT: usize = 300 << 20;

/// Largest exam file, in bytes, read into memory; an export of the previous
/// version takes about 50 KB.
const EXAM_LIMIT: usize = 5 << 20;

/// Form field of the exam file.
const EXAM_FIELD: &str = "exam";

/// Form field of each picture or recording.
const ASSETS_FIELD: &str = "assets";

/// The import route with its body limit: axum's default is 2 MB.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(import_upload))
        .layer(DefaultBodyLimit::max(UPLOAD_LIMIT))
}

/// The form of an import, as the OpenAPI document describes it.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "describes the multipart form in the OpenAPI document; the handler reads the fields as they stream in"
)]
struct ImportForm {
    /// The exam file (JSON).
    #[schema(value_type = String, format = Binary)]
    exam: Vec<u8>,
    /// The pictures and recordings, each under the file name the exam uses.
    #[schema(value_type = Vec<String>, format = Binary)]
    assets: Vec<Vec<u8>>,
}

/// What an import stored.
#[derive(Serialize, ToSchema)]
pub(super) struct ImportedExam {
    /// Id of the new draft.
    id: i64,
    /// Number of sections.
    sections: usize,
    /// Number of items.
    items: usize,
    /// Number of stored pictures and recordings.
    assets: usize,
    /// Names of the uploaded files the exam does not refer to.
    unused: Vec<String>,
}

impl From<Imported> for ImportedExam {
    fn from(imported: Imported) -> Self {
        Self {
            id: imported.id,
            sections: imported.sections,
            items: imported.items,
            assets: imported.assets,
            unused: imported.unused,
        }
    }
}

/// Why an upload was refused, for the teacher who prepared the file.
#[derive(Serialize, ToSchema)]
pub(super) struct UploadRefused {
    /// What is wrong, in English, such as a missing picture's name.
    reason: String,
}

/// Imports an exam as a draft from its JSON file and the pictures and
/// recordings it refers to, matched by file name.
#[utoipa::path(
    post,
    path = "/api/exams/import",
    tag = TAG,
    request_body(content = ImportForm, content_type = "multipart/form-data"),
    responses(
        (status = CREATED, description = "The exam is a draft", body = ImportedExam),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = CONFLICT, description = "An exam with this id is imported already", body = UploadRefused),
        (status = PAYLOAD_TOO_LARGE, description = "A file over 50 MB or a request over 300 MB", body = UploadRefused),
        (status = UNPROCESSABLE_ENTITY, description = "Not a valid exam, or a file it refers to is missing", body = UploadRefused),
    ),
)]
async fn import_upload(
    auth: AuthSession,
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<(StatusCode, Json<ImportedExam>), Response> {
    let teacher =
        (login::require(&auth, Role::Teacher).await).map_err(IntoResponse::into_response)?;
    let failed =
        |error: &dyn std::fmt::Display| internal_error("import exam", error).into_response();
    tokio::fs::create_dir_all(&state.assets_dir)
        .await
        .map_err(|error| failed(&error))?;
    let dir = tempfile::Builder::new()
        .prefix(".import-")
        .tempdir_in(&state.assets_dir)
        .map_err(|error| failed(&error))?;
    let imported = receive_and_import(&state, multipart, dir.path()).await;
    remove_uploads(dir).await;
    let imported = imported?;
    tracing::info!(
        exam = imported.id,
        teacher = teacher.id,
        "exam imported through the browser"
    );
    Ok((StatusCode::CREATED, Json(imported)))
}

/// Saves the uploads into `dir`, then imports the exam with them.
async fn receive_and_import(
    state: &AppState,
    multipart: Multipart,
    dir: &Path,
) -> Result<ImportedExam, Response> {
    let (exam, files) = receive(multipart, dir).await?;
    let imported = import_text(
        &state.pool,
        &exam,
        AssetFiles::Named(&files),
        &state.assets_dir,
    )
    .await
    .map_err(|error| import_refused(&error))?;
    Ok(imported.into())
}

/// Reads the form: the exam file's text, and each other file saved into
/// `dir` under a number, by the name it was sent with.
async fn receive(
    mut multipart: Multipart,
    dir: &Path,
) -> Result<(String, BTreeMap<String, PathBuf>), Response> {
    let mut exam = None;
    let mut files = BTreeMap::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| multipart_refused(&error))?
    {
        match field.name() {
            Some(EXAM_FIELD) if exam.is_none() => exam = Some(read_exam(field).await?),
            Some(ASSETS_FIELD) => {
                let name = base_name(field.file_name().unwrap_or_default());
                check_name(&name, &files)?;
                let path = dir.join(files.len().to_string());
                save(field, &name, &path).await?;
                files.insert(name, path);
            }
            _ => {
                return Err(unprocessable(
                    "the form has one exam file and the files it refers to",
                ));
            }
        }
    }
    let exam = exam.ok_or_else(|| unprocessable("no exam file was sent"))?;
    Ok((exam, files))
}

/// The last part of a sent file name: a browser sends the files of a
/// chosen folder with their path inside it (`assets/sign.png`).
pub(super) fn base_name(sent: &str) -> String {
    sent.rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// Refuses a file without a name and a second file with the same name.
fn check_name(name: &str, files: &BTreeMap<String, PathBuf>) -> Result<(), Response> {
    if name.is_empty() {
        return Err(unprocessable("a file was sent without a name"));
    }
    if files.contains_key(name) {
        return Err(unprocessable(&format!("two files are named {name}")));
    }
    Ok(())
}

/// Reads the exam file, at most [`EXAM_LIMIT`] bytes of UTF-8.
async fn read_exam(mut field: Field<'_>) -> Result<String, Response> {
    let mut bytes = Vec::new();
    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|error| multipart_refused(&error))?
    {
        if bytes.len() + chunk.len() > EXAM_LIMIT {
            return Err(refused(
                StatusCode::PAYLOAD_TOO_LARGE,
                "the exam file is over 5 MB".to_owned(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes).map_err(|_| {
        refused(
            StatusCode::UNPROCESSABLE_ENTITY,
            "the exam file is not UTF-8 text".to_owned(),
        )
    })
}

/// Writes the file `name` to `path` chunk by chunk, at most
/// [`FILE_LIMIT`] bytes.
pub(super) async fn save(mut field: Field<'_>, name: &str, path: &Path) -> Result<(), Response> {
    let failed = |error: std::io::Error| internal_error("upload exam file", &error).into_response();
    let mut file = tokio::fs::File::create(path).await.map_err(failed)?;
    let mut size = 0;
    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|error| multipart_refused(&error))?
    {
        size += chunk.len();
        if size > FILE_LIMIT {
            return Err(refused(
                StatusCode::PAYLOAD_TOO_LARGE,
                format!("{name} is over 50 MB"),
            ));
        }
        file.write_all(&chunk).await.map_err(failed)?;
    }
    file.flush().await.map_err(failed)
}

/// Removes the uploads off the async threads; a folder that cannot be
/// removed is logged, the upload's outcome is what the teacher gets.
pub(super) async fn remove_uploads(dir: TempDir) {
    let path: PathBuf = dir.path().to_owned();
    match tokio::task::spawn_blocking(move || dir.close()).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            tracing::warn!(%error, path = %path.display(), "upload: cannot remove the uploads");
        }
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "upload: cannot remove the uploads");
        }
    }
}

/// The answer to a broken or too large form: the status axum gives it.
pub(super) fn multipart_refused(error: &MultipartError) -> Response {
    refused(error.status(), error.body_text())
}

/// The answer to an exam that cannot be imported.
pub(super) fn import_refused(error: &ImportError) -> Response {
    match error {
        ImportError::Format(_) | ImportError::Invalid(_) => {
            refused(StatusCode::UNPROCESSABLE_ENTITY, error.to_string())
        }
        ImportError::AlreadyImported(_) => refused(StatusCode::CONFLICT, error.to_string()),
        ImportError::File(..) | ImportError::Database(_) => {
            internal_error("import exam", error).into_response()
        }
    }
}

/// `422` with `reason`.
pub(super) fn unprocessable(reason: &str) -> Response {
    refused(StatusCode::UNPROCESSABLE_ENTITY, reason.to_owned())
}

/// `status` with the reason as JSON.
pub(super) fn refused(status: StatusCode, reason: String) -> Response {
    (status, Json(UploadRefused { reason })).into_response()
}

#[cfg(test)]
mod tests {
    use super::base_name;

    #[test]
    fn a_file_name_loses_its_folders() {
        assert_eq!(base_name("sign.png"), "sign.png");
        assert_eq!(base_name("assets/sign.png"), "sign.png");
        assert_eq!(base_name("C:\\exams\\assets\\talk.mp3"), "talk.mp3");
        assert_eq!(base_name("assets/"), "");
    }
}
