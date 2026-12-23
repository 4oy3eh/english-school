//! Integration tests of the content folder (step 2.2a): a teacher sets the
//! folder, sees its exams with whether each is in the bank, and imports one
//! by its folder's name as a draft; a known exam, a name the listing does
//! not give, a Git LFS pointer in place of a recording and a student are
//! refused.
//!
//! The content folder is a temporary one with the made-up exam: the
//! private content repository is never read by the tests.

mod common;
mod exam_fixture;

use std::path::{Path, PathBuf};

use axum::http::StatusCode;
use common::App;
use exam_fixture::{exam_file, import, write_exam};
use serde_json::{Value, json};
use server::db;

/// The folder route.
const FOLDER: &str = "/api/exams/content-folder";

/// The import route.
const IMPORT: &str = "/api/exams/content-folder/import";

/// Moves the exam `write_exam` just wrote into `exams/<name>` of `root`.
fn move_into(app: &App, root: &Path, name: &str) -> Result<(), db::Error> {
    let exams = root.join("exams");
    std::fs::create_dir_all(&exams)?;
    std::fs::rename(app.assets_dir.join("source"), exams.join(name))?;
    Ok(())
}

/// A content folder inside the app's assets directory with two exams: the
/// made-up exam, imported before, and a copy under another id; and a
/// folder without an exam file.
async fn content_folder(app: &App) -> Result<PathBuf, db::Error> {
    let root = app.assets_dir.join("content");
    import(app).await?;
    move_into(app, &root, "made-up-a2")?;
    let mut copy = exam_file();
    copy["id"] = json!("made-up-copy");
    copy["title"] = json!("Made-up copy");
    write_exam(app, &copy, true)?;
    move_into(app, &root, "made-up-copy")?;
    std::fs::create_dir_all(root.join("exams").join("empty"))?;
    Ok(root)
}

/// The listed exams as (folder, imported).
fn listed(folder: &Value) -> Vec<(String, bool)> {
    (folder["exams"].as_array().into_iter().flatten())
        .map(|exam| {
            let name = exam["folder"].as_str().unwrap_or_default().to_owned();
            (name, exam["imported"].as_bool().unwrap_or_default())
        })
        .collect()
}

#[tokio::test]
async fn a_teacher_imports_an_exam_by_its_folder() -> Result<(), db::Error> {
    let app = App::start().await?;
    let cookie = app.login("teacher").await?;
    let root = content_folder(&app).await?;

    let path = root.to_string_lossy();
    let body = json!({ "path": path });
    let (status, folder, _) = app.call("PUT", FOLDER, Some(&cookie), Some(body)).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (folder["found"].as_bool(), folder["is_default"].as_bool()),
        (Some(true), Some(false))
    );
    let expected = vec![
        ("made-up-a2".to_owned(), true),
        ("made-up-copy".to_owned(), false),
    ];
    assert_eq!(listed(&folder), expected);
    assert_eq!(folder["unreadable"][0]["folder"], "empty");

    let body = json!({ "folder": "made-up-copy" });
    let (status, imported, _) = app
        .call("POST", IMPORT, Some(&cookie), Some(body.clone()))
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        (
            &imported["sections"],
            &imported["items"],
            &imported["assets"]
        ),
        (&json!(8), &json!(12), &json!(4))
    );
    let (_, exam, _) = app
        .call(
            "GET",
            &format!("/api/exams/{}", imported["id"]),
            Some(&cookie),
            None,
        )
        .await?;
    assert_eq!(exam["title"], "Made-up copy");
    assert_eq!(exam["status"], "draft");

    let (_, folder, _) = app.call("GET", FOLDER, Some(&cookie), None).await?;
    assert!(listed(&folder).iter().all(|(_, imported)| *imported));
    let (status, refused, _) = app.call("POST", IMPORT, Some(&cookie), Some(body)).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(
        refused["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("made-up-copy"))
    );
    app.stop().await
}

#[tokio::test]
async fn only_a_listed_folder_with_one_exam_file_is_imported() -> Result<(), db::Error> {
    let app = App::start().await?;
    let cookie = app.login("teacher").await?;
    let root = content_folder(&app).await?;
    let body = json!({ "path": root.to_string_lossy() });
    app.call("PUT", FOLDER, Some(&cookie), Some(body)).await?;

    for outside in [
        "../content/exams/made-up-copy",
        "made-up-copy/assets",
        "",
        "nowhere",
    ] {
        let body = json!({ "folder": outside });
        let (status, _, _) = app.call("POST", IMPORT, Some(&cookie), Some(body)).await?;
        assert_eq!(status, StatusCode::NOT_FOUND, "{outside}");
    }
    let body = json!({ "folder": "empty" });
    let (status, refused, _) = app.call("POST", IMPORT, Some(&cookie), Some(body)).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused["reason"], "no .json file in the folder");

    // A clone without Git LFS holds pointers in place of the recordings.
    let mut pointer = exam_file();
    pointer["id"] = json!("made-up-pointer");
    write_exam(&app, &pointer, true)?;
    move_into(&app, &root, "made-up-pointer")?;
    let talk = root.join("exams/made-up-pointer/assets/talk.mp3");
    std::fs::write(
        talk,
        "version https://git-lfs.github.com/spec/v1\noid sha256:00\nsize 1\n",
    )?;
    let body = json!({ "folder": "made-up-pointer" });
    let (status, refused, _) = app.call("POST", IMPORT, Some(&cookie), Some(body)).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let reason = refused["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("talk.mp3: a Git LFS pointer"), "{reason}");
    app.stop().await
}

#[tokio::test]
async fn the_folder_goes_back_to_the_default() -> Result<(), db::Error> {
    let app = App::start().await?;
    let cookie = app.login("teacher").await?;

    let (status, folder, _) = app.call("GET", FOLDER, Some(&cookie), None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(folder["is_default"], true);
    assert!(
        folder["path"]
            .as_str()
            .is_some_and(|path| path.contains("english-school-content"))
    );

    let missing = app
        .assets_dir
        .join("missing")
        .to_string_lossy()
        .into_owned();
    let (_, folder, _) = app
        .call(
            "PUT",
            FOLDER,
            Some(&cookie),
            Some(json!({ "path": missing })),
        )
        .await?;
    assert_eq!(
        (
            folder["found"].as_bool(),
            folder["exams"].as_array().map(Vec::len)
        ),
        (Some(false), Some(0))
    );

    let (_, folder, _) = app
        .call("PUT", FOLDER, Some(&cookie), Some(json!({ "path": "  " })))
        .await?;
    assert_eq!(folder["is_default"], true);
    let long = "x".repeat(1001);
    let (status, _, _) = app
        .call("PUT", FOLDER, Some(&cookie), Some(json!({ "path": long })))
        .await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    app.stop().await
}

#[tokio::test]
async fn a_student_and_a_stranger_are_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let cookie = app.login("student").await?;
    let body = json!({ "folder": "made-up-a2" });
    let calls = [
        ("GET", FOLDER, None),
        ("PUT", FOLDER, Some(json!({ "path": "C:/" }))),
        ("POST", IMPORT, Some(body)),
    ];
    for (method, uri, body) in calls {
        let (status, _, _) = app.call(method, uri, Some(&cookie), body.clone()).await?;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}");
        let (status, _, _) = app.call(method, uri, None, body).await?;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
    app.stop().await
}
