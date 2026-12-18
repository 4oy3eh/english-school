//! Integration tests of exams: an exam file is imported as a draft, a
//! teacher previews it with the answers, gets its files and publishes it;
//! students cannot reach any of it, and a broken import stores nothing.
//!
//! The exam is made up and written at run time: the Cambridge papers are
//! never committed to the public repository.

mod common;

use std::path::{Path, PathBuf};

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::App;
use serde_json::{Value, json};
use server::{
    db,
    exams::{ImportError, import_exam},
};

/// Bytes of the made-up recording; any content will do.
const RECORDING: &[u8] = b"not really an mp3, but served like one";

/// A small exam with every stimulus kind the old papers use most, and one
/// item type the platform does not show yet.
fn exam_file() -> Value {
    json!({
        "id": "made-up-a2", "title": "Made-up A2 test", "level": "A2_KEY", "status": "draft",
        "sections": [
            { "id": "s1", "title": "Reading Part 1", "skill": "reading",
              "stimulus": { "kind": "image_set", "asset_ids": ["sign.png"] },
              "items": [{ "item_type": "single_choice", "id": "q1", "prompt": "What does the sign say?",
                          "options": [{ "kind": "text", "key": "A", "text": "Open" },
                                      { "kind": "text", "key": "B", "text": "Closed" }],
                          "correct": "B", "shuffle_options": false }] },
            { "id": "s2", "title": "Reading Part 2", "skill": "reading",
              "stimulus": { "kind": "matching_pool", "text": "Three friends.",
                            "options": [{ "key": "A", "text": "Ann" }, { "key": "B", "text": "Ben" }] },
              "items": [{ "item_type": "matching", "id": "q2", "prompt": "Who likes tea?", "correct": "B" }] },
            { "id": "s3", "title": "Listening Part 1", "skill": "listening",
              "stimulus": { "kind": "audio_asset", "asset_id": "talk.mp3", "plays": 1, "locked": true },
              "items": [{ "item_type": "gap_fill", "id": "q3", "prompt": "The shop opens on ___.",
                          "accepted": ["Tuesday"], "accepted_variants": ["Tuesday"] }] },
            { "id": "s4", "title": "Writing Part 1", "skill": "writing",
              "stimulus": { "kind": "passage_text", "text": "Write to a friend." },
              "items": [{ "item_type": "open_writing", "id": "q4", "prompt": "Write 25 words.",
                          "word_min": 25, "rubric": "…" }] }
        ]
    })
}

/// Writes `exam` and its files into a folder of the app; returns the JSON
/// file. `with_recording` false leaves `talk.mp3` out.
fn write_exam(app: &App, exam: &Value, with_recording: bool) -> Result<PathBuf, db::Error> {
    let dir = app.assets_dir.join("source");
    std::fs::create_dir_all(dir.join("assets"))?;
    std::fs::write(dir.join("assets").join("sign.png"), b"a sign")?;
    if with_recording {
        std::fs::write(dir.join("assets").join("talk.mp3"), RECORDING)?;
    }
    let file = dir.join("exam.json");
    std::fs::write(&file, exam.to_string())?;
    Ok(file)
}

/// Imports the made-up exam; returns its id.
async fn import(app: &App) -> Result<i64, db::Error> {
    let file = write_exam(app, &exam_file(), true)?;
    let imported = import_exam(app.database.pool(), &file, &app.assets_dir).await?;
    assert_eq!(
        (imported.sections, imported.items, imported.assets),
        (4, 4, 2)
    );
    Ok(imported.id)
}

/// `GET` of `uri` with the cookie and optional headers; status and body.
async fn get_bytes(
    app: &App,
    uri: &str,
    cookie: &str,
    range: Option<&str>,
) -> Result<(StatusCode, Vec<u8>), db::Error> {
    let mut request = Request::get(uri).header(header::COOKIE, cookie);
    if let Some(range) = range {
        request = request.header(header::RANGE, range);
    }
    let response = app.send(request.body(Body::empty())?).await?;
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await?;
    Ok((status, bytes.to_vec()))
}

#[tokio::test]
async fn a_teacher_previews_an_imported_draft_with_its_answers() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;

    let (status, exams, _) = app.call("GET", "/api/exams", Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        exams,
        json!([{ "id": id, "title": "Made-up A2 test", "level": "A2_KEY",
                 "status": "draft", "sections": 4 }])
    );

    let (status, exam, _) = app
        .call("GET", &format!("/api/exams/{id}"), Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK, "{exam}");
    let sections = &exam["sections"];
    assert_eq!(sections[0]["stimulus"]["kind"], "image_set");
    assert_eq!(sections[0]["items"][0]["item"]["correct"], "B");
    assert_eq!(sections[1]["stimulus"]["options"][1]["text"], "Ben");
    assert_eq!(sections[2]["skill"], "listening");
    assert_eq!(
        sections[2]["items"][0]["item"]["accepted"],
        json!(["Tuesday"])
    );
    assert_eq!(
        sections[3]["items"][0]["item"],
        json!({ "item_type": "unsupported", "name": "open_writing" })
    );
    app.stop().await
}

#[tokio::test]
async fn exam_files_are_served_with_ranges_for_seeking() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    let uri = format!("/api/exams/{id}/assets/talk.mp3");

    let (status, body) = get_bytes(&app, &uri, &teacher, None).await?;
    assert_eq!((status, body.as_slice()), (StatusCode::OK, RECORDING));
    let (status, body) = get_bytes(&app, &uri, &teacher, Some("bytes=4-9")).await?;
    assert_eq!(
        (status, body.as_slice()),
        (StatusCode::PARTIAL_CONTENT, &RECORDING[4..=9])
    );

    let missing = format!("/api/exams/{id}/assets/other.mp3");
    let (status, _) = get_bytes(&app, &missing, &teacher, None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn a_teacher_publishes_a_draft_once() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    let publish = format!("/api/exams/{id}/publish");

    let (status, _, _) = app.call("POST", &publish, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = app.call("POST", &publish, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _, _) = app
        .call("POST", "/api/exams/999/publish", Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (_, exams, _) = app.call("GET", "/api/exams", Some(&teacher), None).await?;
    assert_eq!(exams[0]["status"], "published");
    let approver = sqlx::query_scalar!("SELECT published_by FROM exams WHERE id = $1", id)
        .fetch_one(app.database.pool())
        .await?;
    assert_eq!(approver, Some(app.teacher_id));
    app.stop().await
}

#[tokio::test]
async fn students_and_strangers_cannot_reach_exams() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let student = app.login("student").await?;
    let uris = [
        ("GET", "/api/exams".to_owned()),
        ("GET", format!("/api/exams/{id}")),
        ("GET", format!("/api/exams/{id}/assets/sign.png")),
        ("POST", format!("/api/exams/{id}/publish")),
    ];
    for (method, uri) in &uris {
        let (status, _, _) = app.call(method, uri, Some(&student), None).await?;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}");
        let (status, _, _) = app.call(method, uri, None, None).await?;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
    app.stop().await
}

#[tokio::test]
async fn a_broken_import_stores_nothing() -> Result<(), db::Error> {
    let app = App::start().await?;
    let pool = app.database.pool();

    let file = write_exam(&app, &exam_file(), false)?;
    let refused = import_exam(pool, &file, &app.assets_dir).await;
    assert!(
        matches!(&refused, Err(ImportError::Invalid(reason)) if reason.contains("talk.mp3")),
        "{refused:?}"
    );
    let exams = sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM exams"#)
        .fetch_one(pool)
        .await?;
    assert_eq!(exams, 0);
    assert_eq!(copied_files(&app.assets_dir)?, 0);

    import(&app).await?;
    let again = import_exam(
        pool,
        &app.assets_dir.join("source/exam.json"),
        &app.assets_dir,
    )
    .await;
    assert!(
        matches!(&again, Err(ImportError::AlreadyImported(id)) if id == "made-up-a2"),
        "{again:?}"
    );
    assert_eq!(copied_files(&app.assets_dir)?, 2);
    app.stop().await
}

/// Number of files directly in the assets directory (copies of imports).
fn copied_files(dir: &Path) -> Result<usize, db::Error> {
    let mut count = 0;
    for entry in std::fs::read_dir(dir)? {
        if entry?.file_type()?.is_file() {
            count += 1;
        }
    }
    Ok(count)
}
