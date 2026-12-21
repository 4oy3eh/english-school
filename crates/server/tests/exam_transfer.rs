//! Integration tests of moving an exam through the browser: a teacher
//! uploads the exam file with its pictures and recordings, a broken or too
//! large upload stores nothing, an exported `.zip` imports back into the
//! same exam, and the editor adds one file under a free name.
//!
//! The exam is made up and written at run time: the Cambridge papers are
//! never committed to the public repository.

mod common;
mod exam_fixture;

use std::{io::Read, path::Path};

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::App;
use exam_fixture::{RECORDING, exam_file, import};
use serde_json::{Value, json};
use server::{
    db,
    exams::{FILE_LIMIT, import_exam},
};

/// Boundary of the test forms; never inside a file.
const BOUNDARY: &str = "exam-transfer-boundary";

/// A part of a form: the field, the file name and the bytes.
type Part<'a> = (&'a str, &'a str, &'a [u8]);

/// The made-up exam's files under the names it uses; one is sent with its
/// folder, as a browser sends the files of a chosen folder.
const ASSETS: [Part<'static>; 4] = [
    ("assets", "assets/sign.png", b"a sign"),
    ("assets", "scene.png", b"a scene"),
    ("assets", "part4.mp3", RECORDING),
    ("assets", "talk.mp3", RECORDING),
];

/// Posts a multipart form of `parts` to the import route; status and body.
async fn upload(
    app: &App,
    cookie: &str,
    parts: &[Part<'_>],
) -> Result<(StatusCode, Value), db::Error> {
    post_form(app, cookie, "/api/exams/import", parts).await
}

/// Posts a multipart form of `parts` to `uri`; status and body.
async fn post_form(
    app: &App,
    cookie: &str,
    uri: &str,
    parts: &[Part<'_>],
) -> Result<(StatusCode, Value), db::Error> {
    let mut body = Vec::new();
    for (field, file_name, bytes) in parts {
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{file_name}\"\r\n\
                 Content-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    let request = Request::post(uri)
        .header(header::COOKIE, cookie)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(body))?;
    let response = app.send(request).await?;
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await?;
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };
    Ok((status, json))
}

/// The made-up exam file and its files, plus `extra`.
fn exam_form<'a>(exam: &'a [u8], extra: &[Part<'a>]) -> Vec<Part<'a>> {
    let mut parts = vec![("exam", "made-up-a2.json", exam)];
    parts.extend(ASSETS);
    parts.extend_from_slice(extra);
    parts
}

/// Whether a temporary upload folder is left in the assets directory.
fn uploads_left(assets_dir: &Path) -> Result<bool, db::Error> {
    Ok(folders_left(assets_dir, ".import-")? || folders_left(assets_dir, ".upload-")?)
}

/// Whether a folder whose name starts with `prefix` is in `assets_dir`.
fn folders_left(assets_dir: &Path, prefix: &str) -> Result<bool, db::Error> {
    if !assets_dir.exists() {
        return Ok(false);
    }
    for entry in std::fs::read_dir(assets_dir)? {
        if entry?.file_name().to_string_lossy().starts_with(prefix) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[tokio::test]
async fn a_teacher_uploads_an_exam_with_its_files() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam = exam_file().to_string();
    let extra = [("assets", "notes.png", b"not used".as_slice())];

    let (status, imported) = upload(&app, &teacher, &exam_form(exam.as_bytes(), &extra)).await?;
    assert_eq!(status, StatusCode::CREATED, "{imported}");
    assert_eq!(imported["sections"], 8);
    assert_eq!(imported["items"], 12);
    assert_eq!(imported["assets"], 4);
    assert_eq!(imported["unused"], json!(["notes.png"]));
    let id = imported["id"].as_i64().ok_or("no id")?;

    let request = Request::get(format!("/api/exams/{id}/assets/talk.mp3"))
        .header(header::COOKIE, &teacher)
        .body(Body::empty())?;
    let response = app.send(request).await?;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(to_bytes(response.into_body(), 1 << 20).await?, RECORDING);
    assert!(!uploads_left(&app.assets_dir)?);

    let (status, again) = upload(&app, &teacher, &exam_form(exam.as_bytes(), &[])).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(
        again["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("made-up-a2"))
    );
    app.stop().await
}

#[tokio::test]
async fn a_broken_or_too_large_upload_stores_nothing() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam = exam_file().to_string();
    let without_recording: Vec<Part<'_>> = exam_form(exam.as_bytes(), &[])
        .into_iter()
        .filter(|(_, name, _)| *name != "talk.mp3")
        .collect();
    let too_large = vec![0_u8; FILE_LIMIT + 1];
    let twice = [("assets", "sign.png", b"again".as_slice())];

    for (parts, expected, mentions) in [
        (
            without_recording,
            StatusCode::UNPROCESSABLE_ENTITY,
            "talk.mp3",
        ),
        (
            exam_form(exam.as_bytes(), &[("assets", "big.mp3", &too_large)]),
            StatusCode::PAYLOAD_TOO_LARGE,
            "big.mp3",
        ),
        (
            exam_form(exam.as_bytes(), &twice),
            StatusCode::UNPROCESSABLE_ENTITY,
            "sign.png",
        ),
        (
            exam_form(b"{ not json", &[]),
            StatusCode::UNPROCESSABLE_ENTITY,
            "not an exam file",
        ),
        (
            ASSETS.to_vec(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "no exam file",
        ),
    ] {
        let (status, refused) = upload(&app, &teacher, &parts).await?;
        assert_eq!(status, expected, "{refused}");
        let reason = refused["reason"].as_str().unwrap_or_default();
        assert!(reason.contains(mentions), "{reason}");
    }
    let (_, exams, _) = app.call("GET", "/api/exams", Some(&teacher), None).await?;
    assert_eq!(exams, json!([]));
    assert!(!uploads_left(&app.assets_dir)?);

    let student = app.login("student").await?;
    let (status, _) = upload(&app, &student, &exam_form(exam.as_bytes(), &[])).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    app.stop().await
}

/// Unpacks the `.zip` in `bytes` into `dir`; returns the entry names.
fn unpack(bytes: &[u8], dir: &Path) -> Result<Vec<String>, db::Error> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.enclosed_name().ok_or("an entry leaves the folder")?;
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut content = Vec::new();
        entry.read_to_end(&mut content)?;
        std::fs::write(&path, content)?;
        names.push(entry.name()?.into_owned());
    }
    Ok(names)
}

/// Exam `id` as the preview gets it, without the ids the database gave.
async fn preview_without_ids(app: &App, cookie: &str, id: i64) -> Result<Value, db::Error> {
    let (_, mut exam, _) = app
        .call("GET", &format!("/api/exams/{id}"), Some(cookie), None)
        .await?;
    if let Value::Object(fields) = &mut exam {
        fields.remove("id");
    }
    for section in exam["sections"].as_array_mut().into_iter().flatten() {
        if let Value::Object(fields) = section {
            fields.remove("id");
        }
        for item in section["items"].as_array_mut().into_iter().flatten() {
            if let Value::Object(fields) = item {
                fields.remove("id");
            }
        }
    }
    Ok(exam)
}

#[tokio::test]
async fn an_exported_exam_imports_back_the_same() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    let minutes = json!([{ "paper": "listening", "minutes": 40 },
                         { "paper": "reading_writing", "minutes": 70 }]);
    let uri = format!("/api/exams/{id}/papers");
    app.call("PUT", &uri, Some(&teacher), Some(minutes)).await?;
    let before = preview_without_ids(&app, &teacher, id).await?;

    let request = Request::get(format!("/api/exams/{id}/export"))
        .header(header::COOKIE, &teacher)
        .body(Body::empty())?;
    let response = app.send(request).await?;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .and_then(|value| value.to_str().ok()),
        Some("attachment; filename=\"made-up-a2.zip\"")
    );
    let bytes = to_bytes(response.into_body(), 1 << 20).await?;
    let dir = app.assets_dir.join("export");
    let mut names = unpack(&bytes, &dir)?;
    names.sort();
    assert_eq!(
        names,
        [
            "assets/part4.mp3",
            "assets/scene.png",
            "assets/sign.png",
            "assets/talk.mp3",
            "made-up-a2.json"
        ]
    );

    let (status, _, _) = app
        .call("DELETE", &format!("/api/exams/{id}"), Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let again = import_exam(
        app.database.pool(),
        &dir.join("made-up-a2.json"),
        &app.assets_dir,
    )
    .await?;
    assert_eq!(preview_without_ids(&app, &teacher, again.id).await?, before);
    app.stop().await
}

#[tokio::test]
async fn only_teachers_export_existing_exams() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    let student = app.login("student").await?;
    let export = format!("/api/exams/{id}/export");

    let (status, _, _) = app.call("GET", &export, Some(&student), None).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = app.call("GET", &export, None, None).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = app
        .call("GET", "/api/exams/999/export", Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn the_editor_adds_a_file_under_a_free_name() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let cookie = app.login("teacher").await?;
    let uri = format!("/api/exams/{id}/assets");
    let (status, stored) = post_form(
        &app,
        &cookie,
        &uri,
        &[("file", "pics/sign.png", b"new sign")],
    )
    .await?;
    assert_eq!(status, StatusCode::CREATED, "{stored}");
    assert_eq!(stored, json!({ "name": "sign-2.png", "kind": "picture" }));
    let (status, files, _) = app.call("GET", &uri, Some(&cookie), None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        files,
        json!([{ "name": "part4.mp3", "kind": "recording" },
               { "name": "scene.png", "kind": "picture" },
               { "name": "sign-2.png", "kind": "picture" },
               { "name": "sign.png", "kind": "picture" },
               { "name": "talk.mp3", "kind": "recording" }])
    );
    // The old file stays as a published version shows it.
    let request = Request::get(format!("{uri}/sign.png"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())?;
    let bytes = to_bytes(app.send(request).await?.into_body(), 1 << 20).await?;
    assert_eq!(&bytes[..], b"a sign");
    assert!(!uploads_left(&app.assets_dir)?);
    app.stop().await
}

#[tokio::test]
async fn a_wrong_or_too_large_file_is_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let cookie = app.login("teacher").await?;
    let uri = format!("/api/exams/{id}/assets");
    let (status, refused) =
        post_form(&app, &cookie, &uri, &[("file", "notes.txt", b"text")]).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    let big = vec![0_u8; FILE_LIMIT + 1];
    let (status, _) = post_form(&app, &cookie, &uri, &[("file", "big.png", &big)]).await?;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let (status, _) = post_form(
        &app,
        &cookie,
        "/api/exams/999999/assets",
        &[("file", "a.png", b"a")],
    )
    .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let student = app.login("student").await?;
    let (status, _) = post_form(&app, &student, &uri, &[("file", "a.png", b"a")]).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(!uploads_left(&app.assets_dir)?);
    let (_, files, _) = app.call("GET", &uri, Some(&cookie), None).await?;
    assert_eq!(files.as_array().map(Vec::len), Some(4));
    app.stop().await
}
