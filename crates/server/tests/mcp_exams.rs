//! Integration tests of group E of the MCP server (`docs/MCP.md`, step 9):
//! `find_exam_parts`, `compose_exam_draft`, and the changes `create_test`,
//! `set_test_times` and `open_lesson` of `apply_changes`, on the made-up
//! exam.

mod assignment_fixture;
#[allow(
    dead_code,
    reason = "mcp_client needs it; these tests sit no test of the made-up answers"
)]
mod attempt_fixture;
mod common;
mod exam_fixture;
#[allow(
    dead_code,
    reason = "these tests make their own tests instead of the made-up answers handed in"
)]
mod mcp_client;

use assignment_fixture::{at, join, published_exam};
use axum::http::StatusCode;
use common::App;
use mcp_client::{refused, tool};
use serde_json::{Value, json};
use server::db;

/// The model id the tests report.
const MODEL: &str = "claude-opus-5-5";

/// A batch of `changes`, each with a reason.
fn batch(changes: Vec<Value>) -> Value {
    let changes: Vec<Value> = (changes.into_iter())
        .map(|change| json!({ "reason": "The owner asked for it.", "change": change }))
        .collect();
    json!({ "model_id": MODEL, "changes": changes })
}

/// The section ids of `parts` (a `find_exam_parts` answer) titled `title`.
fn sections_titled(parts: &Value, title: &str) -> Vec<i64> {
    (parts["parts"].as_array().into_iter().flatten())
        .filter(|part| part["title"] == title)
        .filter_map(|part| part["section_id"].as_i64())
        .collect()
}

/// `undo_action` of one change.
fn undo(change: &Value) -> Value {
    json!({ "change_id": change["change_id"], "reason": "Not wanted.", "model_id": MODEL })
}

/// A test in a window of `exam` for the student, open from an hour ago
/// until the database's time in `closes` (such as `2 hours`).
async fn window_test(app: &App, exam: i64, closes: &str) -> Result<Value, db::Error> {
    Ok(json!({
        "kind": "create_test", "title": "Listening for group 1", "exam": exam,
        "papers": ["listening"], "minutes": 20,
        "students": [{ "student": app.student_id, "expect_name": "student" }],
        "opens": at(app, "-1 hour").await?, "closes": at(app, closes).await?,
    }))
}

/// The ids of the tests.
async fn tests(app: &App) -> Result<Vec<i64>, db::Error> {
    Ok(sqlx::query_scalar("SELECT id FROM assignments ORDER BY id")
        .fetch_all(app.database.pool())
        .await?)
}

/// The made-up exam published and a copy of it, a draft; their ids.
async fn exam_and_copy(app: &App) -> Result<(String, i64, i64), db::Error> {
    let teacher = app.login("teacher").await?;
    let exam = published_exam(app, &teacher).await?;
    let uri = format!("/api/exams/{exam}/copy");
    let (status, copy, _) = app.call("POST", &uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::CREATED);
    let copy = copy["id"].as_i64().ok_or("no copy")?;
    Ok((teacher, exam, copy))
}

#[tokio::test]
async fn find_exam_parts_lists_the_published_sections() -> Result<(), db::Error> {
    let app = App::start().await?;
    exam_and_copy(&app).await?;
    let listening = json!({ "level": "a2", "skill": "listening" });
    let found = tool(&app, "find_exam_parts", listening).await?;
    let titles: Vec<&str> = (found["parts"].as_array().into_iter().flatten())
        .filter_map(|part| part["title"].as_str())
        .collect();
    assert_eq!(
        titles,
        ["Listening Part 1", "Listening Part 4", "Listening Part 5"],
        "the copy is a draft: not listed"
    );
    let exact = tool(
        &app,
        "find_exam_parts",
        json!({ "level": "A2_KEY", "skill": "use_of_english" }),
    )
    .await?;
    assert_eq!(exact["parts"][0]["title"], "Reading Part 5");
    let tea = json!({ "topic": ["TEA", "coffee"] });
    let tea = tool(&app, "find_exam_parts", tea).await?;
    assert_eq!(tea["parts"][0]["title"], "Reading Part 2");
    assert_eq!(tea["parts"][0]["matched"], json!(["tea"]));
    let message = refused(&app, "find_exam_parts", json!({ "skill": "speaking" })).await?;
    assert!(message.contains("is not one"), "{message}");
    app.stop().await
}

#[tokio::test]
async fn bank_sections_make_a_draft_exam_with_their_files() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (teacher, _, copy) = exam_and_copy(&app).await?;
    let uri = format!("/api/exams/{copy}/publish");
    let (status, _, _) = app.call("POST", &uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let reading = tool(&app, "find_exam_parts", json!({ "part": "Part 1" })).await?;
    let signs = sections_titled(&reading, "Reading Part 1");
    assert_eq!(signs.len(), 2, "the original and the published copy");
    let talk = sections_titled(&reading, "Listening Part 1");
    let sections: Vec<i64> = signs.iter().chain(&talk[..1]).copied().collect();

    let compose = |level: &str| {
        json!({ "model_id": MODEL, "title": "Signs and a talk", "level": level,
                "sections": sections })
    };
    let message = refused(&app, "compose_exam_draft", compose("B1_PRELIMINARY")).await?;
    assert!(message.contains("take sections of one level"), "{message}");
    let composed = tool(&app, "compose_exam_draft", compose("a2_key")).await?;
    let draft = &composed["draft"];
    assert_eq!(
        (draft["state"].clone(), draft["title"].clone()),
        (json!("draft"), json!("Signs and a talk"))
    );
    assert_eq!(draft["problems"], json!([]), "every file is copied");
    assert_eq!(composed["files"], 3);
    let new_exam = draft["exam_id"].as_i64().ok_or("no exam")?;
    let names: Vec<String> =
        sqlx::query_scalar("SELECT name FROM exam_assets WHERE exam_id = $1 ORDER BY name")
            .bind(new_exam)
            .fetch_all(app.database.pool())
            .await?;
    assert_eq!(names, ["sign-2.png", "sign.png", "talk.mp3"]);
    let second: Value = sqlx::query_scalar(
        "SELECT s.stimulus FROM exam_sections s JOIN exam_versions v ON v.id = s.version_id
         WHERE v.exam_id = $1 AND s.position = 1",
    )
    .bind(new_exam)
    .fetch_one(app.database.pool())
    .await?;
    assert_eq!(second["asset_ids"], json!(["sign-2.png"]));
    let message = refused(&app, "undo_action", undo(&composed)).await?;
    assert!(message.contains("made or changed a draft"), "{message}");
    app.stop().await
}

#[tokio::test]
async fn a_test_made_by_claude_is_checked_then_undone() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam = published_exam(&app, &teacher).await?;
    let create = batch(vec![window_test(&app, exam, "2 hours").await?]);
    let checked = tool(&app, "check_changes", create.clone()).await?;
    let what = checked["changes"][0]["what"].as_str().unwrap_or_default();
    assert!(
        what.contains("papers listening, 20 minutes, for student"),
        "{what}"
    );
    assert_eq!(
        tests(&app).await?,
        Vec::<i64>::new(),
        "a check makes no test"
    );

    let created = tool(&app, "apply_changes", create).await?;
    let test = created["changes"][0]["after"]["test"]
        .as_i64()
        .ok_or("no test")?;
    let by: String = sqlx::query_scalar(
        "SELECT u.role FROM assignments a JOIN users u ON u.id = a.created_by WHERE a.id = $1",
    )
    .bind(test)
    .fetch_one(app.database.pool())
    .await?;
    assert_eq!(by, "assistant");
    tool(&app, "undo_action", undo(&created["changes"][0])).await?;
    assert_eq!(
        tests(&app).await?,
        Vec::<i64>::new(),
        "the unused test is deleted"
    );
    app.stop().await
}

#[tokio::test]
async fn a_window_closed_early_says_who_is_writing() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam = published_exam(&app, &teacher).await?;
    let create = batch(vec![window_test(&app, exam, "2 hours").await?]);
    let created = tool(&app, "apply_changes", create).await?;
    let test = created["changes"][0]["after"]["test"]
        .as_i64()
        .ok_or("no test")?;
    let student = app.login("student").await?;
    assert_eq!(join(&app, &student, test).await?.0, StatusCode::CREATED);

    let past = json!({ "kind": "set_test_times", "test": test, "closes": "2020-01-01 10:00" });
    let message = refused(&app, "apply_changes", batch(vec![past])).await?;
    assert!(message.contains("is past"), "{message}");
    let close = json!({ "kind": "set_test_times", "test": test, "closes": "now" });
    let closed = tool(&app, "apply_changes", batch(vec![close])).await?;
    let what = closed["changes"][0]["what"].as_str().unwrap_or_default();
    assert!(
        what.contains("1 students are writing now: their time ends"),
        "{what}"
    );
    assert_eq!(closed["changes"][0]["after"]["writing_now"], 1);

    let undone = tool(&app, "undo_action", undo(&closed["changes"][0])).await?;
    let what = undone["undone"][0]["what"].as_str().unwrap_or_default();
    assert!(what.contains("again"), "{undone}");
    let open: bool = sqlx::query_scalar("SELECT closes_at > now() FROM assignments WHERE id = $1")
        .bind(test)
        .fetch_one(app.database.pool())
        .await?;
    assert!(open, "the close is back");
    let message = refused(&app, "undo_action", undo(&created["changes"][0])).await?;
    assert!(message.contains("a student joined"), "{message}");
    app.stop().await
}

#[tokio::test]
async fn an_on_site_test_starts_now_and_stops() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam = published_exam(&app, &teacher).await?;
    let mut on_site = json!({
        "kind": "create_test", "title": "On site", "exam": exam, "on_site": true,
        "students": [{ "student": app.student_id, "expect_name": "student" }],
    });
    let mut with_window = on_site.clone();
    with_window["opens"] = json!("now");
    let message = refused(&app, "check_changes", batch(vec![with_window])).await?;
    assert!(
        message.contains("an on-site test has no window"),
        "{message}"
    );
    on_site["minutes"] = json!(30);

    let created = tool(&app, "apply_changes", batch(vec![on_site])).await?;
    let test = created["changes"][0]["after"]["test"]
        .as_i64()
        .ok_or("no test")?;
    let start = json!({ "kind": "set_test_times", "test": test, "on_site": "start_now" });
    let started = tool(&app, "apply_changes", batch(vec![start.clone()])).await?;
    tool(&app, "undo_action", undo(&started["changes"][0])).await?;
    let waiting: bool =
        sqlx::query_scalar("SELECT starts_at IS NULL FROM assignments WHERE id = $1")
            .bind(test)
            .fetch_one(app.database.pool())
            .await?;
    assert!(waiting, "the start is undone while nobody joined");

    tool(&app, "apply_changes", batch(vec![start])).await?;
    let student = app.login("student").await?;
    assert_eq!(join(&app, &student, test).await?.0, StatusCode::CREATED);
    let stop = json!({ "kind": "set_test_times", "test": test, "on_site": "stop" });
    let checked = tool(&app, "check_changes", batch(vec![stop.clone()])).await?;
    assert_eq!(checked["changes"][0]["after"]["handed_in"], 1);
    let stopped = tool(&app, "apply_changes", batch(vec![stop])).await?;
    assert_eq!(stopped["changes"][0]["undoable"], false);
    let message = refused(&app, "undo_action", undo(&stopped["changes"][0])).await?;
    assert!(message.contains("stopped a test"), "{message}");
    app.stop().await
}

#[tokio::test]
async fn a_lesson_opens_only_once_applied() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam = published_exam(&app, &teacher).await?;
    let mock = json!({
        "kind": "open_lesson", "exam": exam, "mode": "mock_exam", "papers": ["listening"],
        "minutes": 20, "students": [{ "student": app.student_id, "expect_name": "student" }],
    });
    let lessons = || app.call("GET", "/api/lessons", Some(&teacher), None);

    let mut stranger = mock.clone();
    stranger["teacher"] = json!("nobody");
    let message = refused(&app, "check_changes", batch(vec![stranger])).await?;
    assert!(message.contains("the teachers: teacher"), "{message}");
    let checked = tool(&app, "check_changes", batch(vec![mock.clone()])).await?;
    assert!(
        checked["changes"][0]["what"]
            .as_str()
            .unwrap_or_default()
            .contains("opens once applied"),
        "{checked}"
    );
    assert_eq!(lessons().await?.1, json!([]), "a check opens no room");
    assert_eq!(tests(&app).await?, Vec::<i64>::new());

    let together = json!({
        "kind": "open_lesson", "exam": exam, "mode": "together",
        "students": [{ "student": app.student_id, "expect_name": "student" }],
    });
    let opened = tool(&app, "apply_changes", batch(vec![mock, together])).await?;
    let link = opened["changes"][0]["link"].as_str().unwrap_or_default();
    assert!(link.contains("/lessons/"), "{opened}");
    let (_, rooms, _) = lessons().await?;
    let modes: Vec<Value> = (rooms.as_array().into_iter().flatten())
        .map(|room| room["answer_mode"].clone())
        .collect();
    assert_eq!(
        modes,
        [json!("shared"), json!("individual")],
        "newest first"
    );
    assert_eq!(tests(&app).await?.len(), 1, "the mock exam's on-site test");

    let message = refused(&app, "undo_action", undo(&opened["changes"][0])).await?;
    assert!(message.contains("opened a lesson room"), "{message}");
    app.stop().await
}
