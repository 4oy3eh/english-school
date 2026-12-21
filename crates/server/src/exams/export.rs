//! `GET /api/exams/{id}/export`: the current version of an exam as a `.zip`
//! of `<id>.json` and an `assets/` folder, the layout `server import-exam`
//! and the browser import read. The answer key is inside.
//!
//! The JSON is rebuilt from the stored rows: each section's stimulus and
//! each item are kept verbatim, as stored, and the year and the minutes of
//! each paper of the version are added. The archive is written on a blocking thread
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
use sqlx::{PgConnection, PgPool};
use tokio::sync::mpsc;
use utoipa_axum::{router::OpenApiRouter, routes};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::{
    TAG,
    content::to_text,
    exam::{Which, load_exam},
    internal_error,
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db, login,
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
        .map_err(|error| internal_error("export exam", &*error))?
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

/// Reads the current version of exam `id` back as its export; `None` when
/// the exam does not exist.
async fn load_export(
    pool: &PgPool,
    id: i64,
    assets_dir: &Path,
) -> Result<Option<Export>, db::Error> {
    let mut connection = pool.acquire().await?;
    let Some(exam) = load_exam(&mut connection, id, Which::Current).await? else {
        return Ok(None);
    };
    let source_id = sqlx::query_scalar!("SELECT source_id FROM exams WHERE id = $1", id)
        .fetch_one(&mut *connection)
        .await?;
    let paper_minutes: Map<String, Value> = (exam.papers.iter())
        .map(|each| Ok((to_text(&each.paper)?, each.minutes.into())))
        .collect::<Result<_, serde_json::Error>>()?;
    let assets = sqlx::query!(
        "SELECT id, name, extension FROM exam_assets WHERE exam_id = $1 ORDER BY name",
        id
    )
    .fetch_all(&mut *connection)
    .await?;
    let json = json!({
        "id": source_id, "title": exam.title, "level": exam.level, "year": exam.year,
        "paper_minutes": paper_minutes,
        "sections": load_sections(&mut connection, id, exam.version).await?,
    });
    Ok(Some(Export {
        name: file_name(&source_id),
        json: json.to_string().into_bytes(),
        assets: (assets.into_iter())
            .map(|row| {
                let path = assets_dir.join(format!("{}.{}", row.id, row.extension));
                (row.name, path)
            })
            .collect(),
    }))
}

/// The sections of version `version` of exam `id` in order, each with its
/// items, as stored.
async fn load_sections(
    connection: &mut PgConnection,
    id: i64,
    version: i32,
) -> Result<Vec<Value>, sqlx::Error> {
    let sections = sqlx::query!(
        "SELECT s.id, s.title, s.skill, s.reported_skill, s.stimulus FROM exam_sections s
         JOIN exam_versions v ON v.id = s.version_id
         WHERE v.exam_id = $1 AND v.number = $2 ORDER BY s.position",
        id,
        version
    )
    .fetch_all(&mut *connection)
    .await?;
    let items = sqlx::query!(
        "SELECT i.section_id, i.content FROM exam_items i
         JOIN exam_sections s ON s.id = i.section_id
         JOIN exam_versions v ON v.id = s.version_id
         WHERE v.exam_id = $1 AND v.number = $2 ORDER BY s.position, i.position",
        id,
        version
    )
    .fetch_all(connection)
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
