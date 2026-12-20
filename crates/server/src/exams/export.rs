//! `GET /api/exams/{id}/export`: an exam as a `.zip` of `<id>.json` and an
//! `assets/` folder, the layout `server import-exam` and the browser import
//! read. The answer key is inside.
//!
//! The JSON is rebuilt from the stored rows: each section's stimulus and
//! each item are kept verbatim, as imported, and the year and the minutes
//! of each paper are added. The archive is written on a blocking thread
//! without compression (pictures and recordings are compressed already) and
//! streamed through a bounded channel, so a large exam is never held in
//! memory.

use std::{
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
};

use axum::{
    body::{Body, Bytes},
    extract::{Path as UrlPath, State},
    http::{StatusCode, header},
    response::Response,
};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use tokio::sync::mpsc;
use utoipa_axum::{router::OpenApiRouter, routes};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::{TAG, internal_error};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    login,
};

/// Bytes sent to the response at a time.
const CHUNK: usize = 64 << 10;

/// Chunks waiting for the client before the writer pauses.
const CHANNEL_CHUNKS: usize = 4;

/// The export route with its OpenAPI operation.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(export_exam))
}

/// An exam ready to be written: its file name, JSON and files.
struct Export {
    /// File name without extension, from the exam's source id.
    name: String,
    /// The exam file.
    json: Vec<u8>,
    /// The stored files: the name the exam uses and the file on disk.
    assets: Vec<(String, PathBuf)>,
}

/// Downloads an exam as a `.zip` of its JSON file and its pictures and
/// recordings, answer key included; the browser import takes it back.
#[utoipa::path(
    get,
    path = "/api/exams/{id}/export",
    tag = TAG,
    params(("id" = i64, Path, description = "Exam id")),
    responses(
        (status = OK, description = "The archive", content_type = "application/zip", body = Vec<u8>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such exam"),
    ),
)]
async fn export_exam(
    auth: AuthSession,
    State(state): State<AppState>,
    UrlPath(id): UrlPath<i64>,
) -> Result<Response, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let export = load_export(&state.pool, id, &state.assets_dir)
        .await
        .map_err(|error| internal_error("export exam", &error))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let disposition = format!("attachment; filename=\"{}.zip\"", export.name);
    let (sender, receiver) = mpsc::channel(CHANNEL_CHUNKS);
    tokio::task::spawn_blocking(move || {
        let writer = ChannelWriter::new(sender.clone());
        if let Err(error) = write_zip(&export, writer) {
            tracing::warn!(%error, exam = id, "export exam: the archive was cut short");
            // The client sees a broken download instead of a short archive.
            let _ = sender.blocking_send(Err(io::Error::other(error)));
        }
    });
    tracing::info!(exam = id, teacher = teacher.id, "exam export started");
    let body = futures_util::stream::unfold(receiver, |mut receiver| async move {
        receiver.recv().await.map(|chunk| (chunk, receiver))
    });
    Response::builder()
        .header(header::CONTENT_TYPE, "application/zip")
        .header(header::CONTENT_DISPOSITION, disposition)
        .body(Body::from_stream(body))
        .map_err(|error| internal_error("export exam", &error))
}

/// Reads exam `id` back as its export; `None` when it does not exist.
async fn load_export(
    pool: &PgPool,
    id: i64,
    assets_dir: &Path,
) -> Result<Option<Export>, sqlx::Error> {
    let Some(exam) = sqlx::query!(
        "SELECT source_id, title, level, year FROM exams WHERE id = $1",
        id
    )
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };
    let papers = sqlx::query!(
        "SELECT paper, minutes FROM exam_papers WHERE exam_id = $1 ORDER BY paper",
        id
    )
    .fetch_all(pool)
    .await?;
    let paper_minutes: Map<String, Value> = (papers.into_iter())
        .map(|row| (row.paper, row.minutes.into()))
        .collect();
    let assets = sqlx::query!(
        "SELECT id, name, extension FROM exam_assets WHERE exam_id = $1 ORDER BY name",
        id
    )
    .fetch_all(pool)
    .await?;
    let json = json!({
        "id": exam.source_id, "title": exam.title, "level": exam.level, "year": exam.year,
        "paper_minutes": paper_minutes, "sections": load_sections(pool, id).await?,
    });
    Ok(Some(Export {
        name: file_name(&exam.source_id),
        json: json.to_string().into_bytes(),
        assets: (assets.into_iter())
            .map(|row| {
                let path = assets_dir.join(format!("{}.{}", row.id, row.extension));
                (row.name, path)
            })
            .collect(),
    }))
}

/// The sections of exam `id` in order, each with its items, as imported.
async fn load_sections(pool: &PgPool, id: i64) -> Result<Vec<Value>, sqlx::Error> {
    let sections = sqlx::query!(
        "SELECT id, title, skill, reported_skill, stimulus FROM exam_sections
         WHERE exam_id = $1 ORDER BY position",
        id
    )
    .fetch_all(pool)
    .await?;
    let items = sqlx::query!(
        "SELECT i.section_id, i.content FROM exam_items i
         JOIN exam_sections s ON s.id = i.section_id
         WHERE s.exam_id = $1 ORDER BY s.position, i.position",
        id
    )
    .fetch_all(pool)
    .await?;
    Ok(sections
        .into_iter()
        .map(|section| {
            let section_items: Vec<&Value> = (items.iter())
                .filter(|item| item.section_id == section.id)
                .map(|item| &item.content)
                .collect();
            let mut value = json!({
                "title": section.title, "skill": section.skill,
                "stimulus": section.stimulus, "items": section_items,
            });
            if let (Some(reported), Value::Object(fields)) = (section.reported_skill, &mut value) {
                fields.insert("reported_skill".to_owned(), reported.into());
            }
            value
        })
        .collect())
}

/// `source_id` as a file name: letters, digits, `.`, `_` and `-` kept,
/// anything else (a slash, a quote) made a `-`.
fn file_name(source_id: &str) -> String {
    source_id
        .chars()
        .map(|char| {
            if char.is_ascii_alphanumeric() || matches!(char, '.' | '_' | '-') {
                char
            } else {
                '-'
            }
        })
        .collect()
}

/// Writes the archive of `export` to `out`.
fn write_zip(export: &Export, out: ChannelWriter) -> zip::result::ZipResult<()> {
    let mut zip = ZipWriter::new_stream(out);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file(format!("{}.json", export.name), options)?;
    zip.write_all(&export.json)?;
    for (name, path) in &export.assets {
        zip.start_file(format!("assets/{name}"), options)?;
        io::copy(&mut File::open(path)?, &mut zip)?;
    }
    zip.finish()?.into_inner().flush()?;
    Ok(())
}

/// Sends what is written to the response body in chunks of [`CHUNK`]
/// bytes; fails once the client is gone.
struct ChannelWriter {
    sender: mpsc::Sender<io::Result<Bytes>>,
    buffer: Vec<u8>,
}

impl ChannelWriter {
    /// A writer into `sender`.
    fn new(sender: mpsc::Sender<io::Result<Bytes>>) -> Self {
        Self {
            sender,
            buffer: Vec::with_capacity(CHUNK),
        }
    }

    /// Sends the buffered bytes, waiting while the channel is full.
    fn send(&mut self) -> io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let chunk = Bytes::from(std::mem::replace(
            &mut self.buffer,
            Vec::with_capacity(CHUNK),
        ));
        self.sender
            .blocking_send(Ok(chunk))
            .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))
    }
}

impl Write for ChannelWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let taken = bytes.len().min(CHUNK - self.buffer.len());
        self.buffer.extend_from_slice(&bytes[..taken]);
        if self.buffer.len() == CHUNK {
            self.send()?;
        }
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.send()
    }
}

#[cfg(test)]
mod tests {
    use super::file_name;

    #[test]
    fn a_file_name_keeps_only_safe_characters() {
        assert_eq!(file_name("a2-2022"), "a2-2022");
        assert_eq!(file_name("b1/2022 \"x\""), "b1-2022--x-");
    }
}
