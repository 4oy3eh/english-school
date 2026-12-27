//! The files of an exam as the editor sees them: the list of its pictures
//! and recordings, and one new file uploaded from the editor.
//!
//! Files belong to the exam, not to a version, so a new file never takes
//! the name of one a published version shows: a name in use gets a number
//! (`sign-2.png`). The file is written in chunks to a temporary folder
//! inside the assets directory and moved into place once its row is in.

use std::{collections::BTreeSet, path::Path as FilePath};

use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    import::asset_extension,
    internal_error,
    upload::{
        FILE_LIMIT, UploadRefused, base_name, multipart_refused, remove_uploads, save,
        unprocessable,
    },
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    login,
};

/// Room for the form around the file, in bytes.
const FORM_SLACK: usize = 64 << 10;

/// Form field of the file.
const FILE_FIELD: &str = "file";

/// Extensions of the recordings; the other allowed ones are pictures.
pub(crate) const RECORDINGS: [&str; 4] = ["mp3", "m4a", "ogg", "wav"];

/// The file routes with their body limit: one file and its form.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_files, upload_file))
        .layer(DefaultBodyLimit::max(FILE_LIMIT + FORM_SLACK))
}

/// What a file of an exam is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
enum FileKind {
    /// A picture.
    Picture,
    /// A recording.
    Recording,
}

/// A picture or recording of an exam.
#[derive(Serialize, ToSchema)]
struct ExamFile {
    /// The name the stimulus and the items use.
    name: String,
    /// Picture or recording.
    kind: FileKind,
}

/// The kind of a file with `extension`.
fn kind_of(extension: &str) -> FileKind {
    if RECORDINGS.contains(&extension) {
        FileKind::Recording
    } else {
        FileKind::Picture
    }
}

/// The pictures and recordings of an exam, by name.
#[utoipa::path(
    get,
    path = "/api/exams/{id}/assets",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = OK, description = "The files, by name", body = Vec<ExamFile>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
    ),
)]
async fn list_files(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<ExamFile>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let failed = |error: sqlx::Error| internal_error("list exam files", &error);
    let mut connection = state.pool.acquire().await.map_err(failed)?;
    if !exam_exists(&mut connection, id).await.map_err(failed)? {
        return Err(StatusCode::NOT_FOUND);
    }
    let rows = sqlx::query!(
        "SELECT name, extension FROM exam_assets WHERE exam_id = $1 ORDER BY name",
        id
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|row| ExamFile {
                kind: kind_of(&row.extension),
                name: row.name,
            })
            .collect(),
    ))
}

/// Whether exam `id` exists.
async fn exam_exists(connection: &mut PgConnection, id: i64) -> Result<bool, sqlx::Error> {
    let found = sqlx::query_scalar!(r#"SELECT 1 AS "one!" FROM exams WHERE id = $1"#, id)
        .fetch_optional(connection)
        .await?;
    Ok(found.is_some())
}

/// The form of a file upload, as the OpenAPI document describes it.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "describes the multipart form in the OpenAPI document; the handler reads the field as it streams in"
)]
struct FileForm {
    /// The picture or recording.
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

/// Adds a picture or recording to an exam under the name it was sent with,
/// or with a number when that name is in use.
#[utoipa::path(
    post,
    path = "/api/exams/{id}/assets",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    request_body(content = FileForm, content_type = "multipart/form-data"),
    responses(
        (status = CREATED, description = "The stored file and its name", body = ExamFile),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
        (status = PAYLOAD_TOO_LARGE, description = "A file over 50 MB", body = UploadRefused),
        (status = UNPROCESSABLE_ENTITY, description = "No file, or not a picture or recording", body = UploadRefused),
    ),
)]
async fn upload_file(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    multipart: Multipart,
) -> Result<(StatusCode, Json<ExamFile>), Response> {
    let teacher =
        (login::require(&auth, Role::Teacher).await).map_err(IntoResponse::into_response)?;
    let failed =
        |error: &dyn std::fmt::Display| internal_error("upload exam file", error).into_response();
    let mut connection = state.pool.acquire().await.map_err(|error| failed(&error))?;
    if !exam_exists(&mut connection, id)
        .await
        .map_err(|error| failed(&error))?
    {
        return Err(StatusCode::NOT_FOUND.into_response());
    }
    drop(connection);
    tokio::fs::create_dir_all(&state.assets_dir)
        .await
        .map_err(|error| failed(&error))?;
    let dir = tempfile::Builder::new()
        .prefix(".upload-")
        .tempdir_in(&state.assets_dir)
        .map_err(|error| failed(&error))?;
    let stored = receive_and_store(&state, id, multipart, dir.path()).await;
    remove_uploads(dir).await;
    let stored = stored?;
    tracing::info!(
        exam = id,
        teacher = teacher.id,
        name = stored.name,
        "exam file uploaded"
    );
    Ok((StatusCode::CREATED, Json(stored)))
}

/// Saves the form's one file into `dir`, then stores it with exam `id`.
async fn receive_and_store(
    state: &AppState,
    id: i64,
    mut multipart: Multipart,
    dir: &FilePath,
) -> Result<ExamFile, Response> {
    let field = multipart
        .next_field()
        .await
        .map_err(|error| multipart_refused(&error))?
        .filter(|field| field.name() == Some(FILE_FIELD))
        .ok_or_else(|| unprocessable("the form has one file"))?;
    let name = base_name(field.file_name().unwrap_or_default());
    let extension = asset_extension(&name).ok_or_else(|| {
        unprocessable(&format!(
            "{name}: a picture (png, jpg, gif, webp) or a recording (mp3, m4a, ogg, wav) is needed"
        ))
    })?;
    let path = dir.join("file");
    save(field, &name, &path).await?;
    store(state, id, &name, &extension, &path)
        .await
        .map_err(|error| internal_error("upload exam file", &error).into_response())
}

/// Inserts the file's row under a free name and moves the file at `path`
/// into the assets directory, in one transaction.
async fn store(
    state: &AppState,
    id: i64,
    name: &str,
    extension: &str,
    path: &FilePath,
) -> Result<ExamFile, StoreError> {
    let mut transaction = state.pool.begin().await?;
    // Uploads to one exam go one at a time, so the free name stays free.
    sqlx::query_scalar!("SELECT id FROM exams WHERE id = $1 FOR UPDATE", id)
        .fetch_one(&mut *transaction)
        .await?;
    let taken: BTreeSet<String> =
        sqlx::query_scalar!("SELECT name FROM exam_assets WHERE exam_id = $1", id)
            .fetch_all(&mut *transaction)
            .await?
            .into_iter()
            .collect();
    let name = free_name(name, &taken);
    let asset = sqlx::query_scalar!(
        "INSERT INTO exam_assets (exam_id, name, extension) VALUES ($1, $2, $3) RETURNING id",
        id,
        name,
        extension
    )
    .fetch_one(&mut *transaction)
    .await?;
    let target = state.assets_dir.join(format!("{asset}.{extension}"));
    tokio::fs::rename(path, &target).await?;
    if let Err(error) = transaction.commit().await {
        if let Err(removed) = tokio::fs::remove_file(&target).await {
            tracing::warn!(error = %removed, path = %target.display(), "upload: cannot remove the file");
        }
        return Err(error.into());
    }
    Ok(ExamFile {
        kind: kind_of(extension),
        name,
    })
}

/// Why a file could not be stored.
#[derive(Debug)]
enum StoreError {
    /// The database failed.
    Database(sqlx::Error),
    /// The file could not be moved into place.
    File(std::io::Error),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "database: {error}"),
            Self::File(error) => write!(formatter, "file: {error}"),
        }
    }
}

impl From<sqlx::Error> for StoreError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        Self::File(error)
    }
}

/// `name`, or with `-2`, `-3`, ... before its extension when `taken` has it.
pub(super) fn free_name(name: &str, taken: &BTreeSet<String>) -> String {
    if !taken.contains(name) {
        return name.to_owned();
    }
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    // Of `taken.len() + 1` numbers at least one is free.
    (2..=taken.len() + 2)
        .map(|number| format!("{stem}-{number}.{extension}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or_else(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{FileKind, free_name, kind_of};

    #[test]
    fn a_name_in_use_gets_a_number() {
        let taken: BTreeSet<String> = ["sign.png", "sign-2.png"].map(String::from).into();
        assert_eq!(free_name("scene.png", &taken), "scene.png");
        assert_eq!(free_name("sign.png", &taken), "sign-3.png");
        assert_eq!(free_name("my.sign.png", &taken), "my.sign.png");
    }

    #[test]
    fn recordings_are_told_from_pictures_by_extension() {
        assert_eq!(kind_of("mp3"), FileKind::Recording);
        assert_eq!(kind_of("webp"), FileKind::Picture);
    }
}
