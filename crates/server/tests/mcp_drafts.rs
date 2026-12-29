//! Integration tests of group D of the MCP server (`docs/MCP.md`, step 8):
//! `import_exam_draft` and `edit_exam_draft`, which make and change exam
//! drafts only, and `student_report_data`; and `import_listening_clues`
//! (step 12).
//!
//! The content folder is a temporary one with the made-up exam: the
//! private content repository is never read by the tests.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;
mod mcp_client;

use axum::http::StatusCode;
use common::App;
use exam_fixture::{exam_file, write_clues, write_exam};
use mcp_client::{handed_in, marks, refused, tool};
use serde_json::{Value, json};
use server::db;

/// The model id the tests report.
const MODEL: &str = "claude-opus-5-5";

/// A content folder in the app's assets directory holding the made-up exam
/// in `exams/made-up-a2`, set as the school's.
async fn content_folder(app: &App) -> Result<(), db::Error> {
    let root = app.assets_dir.join("content");
    write_exam(app, &exam_file(), true)?;
    std::fs::create_dir_all(root.join("exams"))?;
    std::fs::rename(
        app.assets_dir.join("source"),
        root.join("exams").join("made-up-a2"),
    )?;
    sqlx::query("UPDATE school_settings SET content_folder = $1")
        .bind(root.to_string_lossy().into_owned())
        .execute(app.database.pool())
        .await?;
    Ok(())
}

/// The made-up exam imported through `import_exam_draft`; its answer.
async fn imported(app: &App) -> Result<Value, db::Error> {
    content_folder(app).await?;
    tool(
        app,
        "import_exam_draft",
        json!({ "model_id": MODEL, "folder": "made-up-a2" }),
    )
    .await
}

/// `edit_exam_draft` on `exam` with `operations`.
fn edit(exam: &Value, operations: &Value) -> Value {
    json!({ "model_id": MODEL, "exam_id": exam, "reason": "The key misses a spelling.",
            "operations": operations })
}

/// The items of the outline `draft` as (id, type, key), in order.
fn items(draft: &Value) -> Vec<(i64, String, String)> {
    (draft["sections"].as_array().into_iter().flatten())
        .flat_map(|section| section["items"].as_array().cloned().unwrap_or_default())
        .map(|item| {
            let text = |name: &str| item[name].as_str().unwrap_or_default().to_owned();
            (
                item["item_id"].as_i64().unwrap_or_default(),
                text("item_type"),
                text("key"),
            )
        })
        .collect()
}

/// The id of the outline's first item of `kind`.
fn first_of(draft: &Value, kind: &str) -> Result<i64, db::Error> {
    (items(draft).into_iter())
        .find(|(_, item_type, _)| item_type == kind)
        .map(|(id, _, _)| id)
        .ok_or_else(|| format!("no {kind} item").into())
}

#[tokio::test]
async fn an_exam_of_the_content_folder_becomes_a_draft() -> Result<(), db::Error> {
    let app = App::start().await?;
    content_folder(&app).await?;
    let wrong = json!({ "model_id": MODEL, "folder": "../content/exams/made-up-a2" });
    let message = refused(&app, "import_exam_draft", wrong).await?;
    assert!(
        message.contains("not in the bank yet: made-up-a2"),
        "{message}"
    );

    let ask = json!({ "model_id": MODEL, "folder": "made-up-a2" });
    let answer = tool(&app, "import_exam_draft", ask.clone()).await?;
    assert_eq!(
        (&answer["sections"], &answer["items"], &answer["assets"]),
        (&json!(8), &json!(12), &json!(4))
    );
    assert_eq!(answer["title"], "Made-up A2 test");
    assert_eq!(answer["problems"], json!([]));
    let exam = answer["exam_id"].as_i64().ok_or("no exam id")?;
    assert_eq!(
        answer["preview"],
        format!("http://127.0.0.1:8080/teacher/exams/{exam}")
    );
    let state: String = sqlx::query_scalar("SELECT state FROM exam_versions WHERE exam_id = $1")
        .bind(exam)
        .fetch_one(app.database.pool())
        .await?;
    assert_eq!(state, "draft");

    let again = refused(&app, "import_exam_draft", ask).await?;
    assert!(
        again.contains(&format!("in the bank already as exam {exam}")),
        "{again}"
    );
    let undo = json!({ "change_id": answer["change_id"], "reason": "test", "model_id": MODEL });
    let kept = refused(&app, "undo_action", undo).await?;
    assert!(kept.contains("draft"), "{kept}");
    app.stop().await
}

/// How many Listening items have clues, and how many clues there are.
async fn clue_counts(app: &App) -> Result<(i64, i64), db::Error> {
    let items: i64 = sqlx::query_scalar("SELECT count(*) FROM listening_clue_items")
        .fetch_one(app.database.pool())
        .await?;
    let clues: i64 = sqlx::query_scalar("SELECT count(*) FROM listening_clues")
        .fetch_one(app.database.pool())
        .await?;
    Ok((items, clues))
}

#[tokio::test]
async fn the_listening_clues_come_with_the_exam_and_are_imported_again() -> Result<(), db::Error> {
    let app = App::start().await?;
    let ask = json!({ "model_id": MODEL, "folder": "made-up-a2" });
    content_folder(&app).await?;
    let folder = app
        .assets_dir
        .join("content")
        .join("exams")
        .join("made-up-a2");
    let message = refused(&app, "import_listening_clues", ask.clone()).await?;
    assert!(
        message.contains("no assets-src/listening-clues.json"),
        "{message}"
    );

    write_clues(&folder, "q3")?;
    let message = refused(&app, "import_listening_clues", ask.clone()).await?;
    assert!(message.contains("not in the bank"), "{message}");
    let answer = tool(&app, "import_exam_draft", ask.clone()).await?;
    assert_eq!(answer["clues"], 1, "the gap of Listening Part 1");
    assert_eq!(clue_counts(&app).await?, (1, 2));

    let again = tool(&app, "import_listening_clues", ask.clone()).await?;
    assert_eq!(
        (&again["items"], &again["clues"], &again["replaced"]),
        (&json!(1), &json!(2), &json!(1))
    );
    assert_eq!(again["exam_id"], answer["exam_id"]);
    let undo = json!({ "change_id": again["change_id"], "reason": "test", "model_id": MODEL });
    let kept = refused(&app, "undo_action", undo).await?;
    assert!(kept.contains("import_listening_clues"), "{kept}");

    write_clues(&folder, "q99")?;
    let message = refused(&app, "import_listening_clues", ask).await?;
    assert!(message.contains("question q99"), "{message}");
    assert_eq!(
        clue_counts(&app).await?,
        (1, 2),
        "a refused file changes nothing"
    );
    app.stop().await
}

#[tokio::test]
async fn a_draft_is_edited_all_or_nothing() -> Result<(), db::Error> {
    let app = App::start().await?;
    let exam = imported(&app).await?["exam_id"].clone();
    let outline = tool(&app, "edit_exam_draft", edit(&exam, &json!([]))).await?;
    assert!(outline.get("change_id").is_none(), "{outline}");
    let draft = &outline["draft"];
    assert_eq!(draft["state"], "draft");
    let gap = first_of(draft, "gap_fill")?;
    let section = draft["sections"][0]["section_id"].clone();

    let set = json!([{ "op": "set_item", "item_id": gap,
                       "fields": { "accepted": ["Tuesday", "Tues"] } }]);
    let answer = tool(&app, "edit_exam_draft", edit(&exam, &set)).await?;
    assert!(answer["change_id"].is_i64());
    let key = |draft: &Value| items(draft).into_iter().find(|(id, ..)| *id == gap);
    assert_eq!(
        key(&answer["draft"]).map(|(.., key)| key).as_deref(),
        Some("Tuesday / Tues")
    );

    let added = json!({ "item_type": "single_choice", "prompt": "Which day?",
                        "options": [{ "kind": "text", "key": "A", "text": "Monday" },
                                    { "kind": "text", "key": "B", "text": "Friday" }],
                        "correct": "A" });
    let both = json!([{ "op": "add_item", "section_id": section, "item": added },
                      { "op": "remove_item", "item_id": 999_999 }]);
    let message = refused(&app, "edit_exam_draft", edit(&exam, &both)).await?;
    assert!(
        message.starts_with("operation 2 (remove_item): no item 999999"),
        "{message}"
    );
    let after = tool(&app, "edit_exam_draft", edit(&exam, &json!([]))).await?;
    assert_eq!(
        items(&after["draft"]).len(),
        12,
        "the batch was rolled back"
    );

    let broken = json!([{ "op": "set_item", "item_id": gap, "fields": { "accepted": "Tuesday" } }]);
    let message = refused(&app, "edit_exam_draft", edit(&exam, &broken)).await?;
    assert!(message.contains("not an item"), "{message}");
    let add = json!([{ "op": "add_item", "section_id": section, "item": added }]);
    let answer = tool(&app, "edit_exam_draft", edit(&exam, &add)).await?;
    assert_eq!(answer["created"][0]["operation"], 1);
    assert_eq!(items(&answer["draft"]).len(), 13);
    app.stop().await
}

#[tokio::test]
async fn a_published_exam_is_edited_in_a_new_draft() -> Result<(), db::Error> {
    let app = App::start().await?;
    let exam = imported(&app).await?["exam_id"].clone();
    let cookie = app.login("teacher").await?;
    let publish = format!("/api/exams/{exam}/publish");
    let (status, _, _) = app.call("POST", &publish, Some(&cookie), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let published = tool(&app, "edit_exam_draft", edit(&exam, &json!([]))).await?;
    assert_eq!(published["made_draft"], true);
    let gap = first_of(&published["draft"], "gap_fill")?;
    let show = json!({ "model_id": MODEL, "exam_id": exam, "reason": "Look at the item.",
                       "show": [gap] });
    let shown = tool(&app, "edit_exam_draft", show).await?;
    assert_eq!(
        shown["contents"][0]["content"]["accepted"],
        json!(["Tuesday"])
    );

    let set = json!([{ "op": "set_item", "item_id": gap, "fields": { "accepted": ["Tue"] } }]);
    tool(&app, "edit_exam_draft", edit(&exam, &set)).await?;
    let keys: Vec<Value> = sqlx::query_scalar(
        "SELECT i.content -> 'accepted' FROM exam_items i
         JOIN exam_sections s ON s.id = i.section_id
         JOIN exam_versions v ON v.id = s.version_id
         WHERE v.exam_id = $1 AND i.content ->> 'item_type' = 'gap_fill'
           AND i.content ->> 'prompt' LIKE 'The shop%' ORDER BY v.number",
    )
    .bind(exam.as_i64())
    .fetch_all(app.database.pool())
    .await?;
    assert_eq!(
        keys,
        [json!(["Tuesday"]), json!(["Tue"])],
        "the published one is untouched"
    );
    app.stop().await
}

#[tokio::test]
async fn a_report_has_the_marks_mistakes_time_and_flags() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let job = tool(&app, "next_ai_job", json!({})).await?["job"].clone();
    let finish = json!({ "job_id": job["job_id"], "result": marks(3), "model_id": MODEL });
    tool(&app, "finish_ai_job", finish).await?;
    let ask = json!({ "test_id": started.test_id, "student_id": app.student_id });
    let report = tool(&app, "student_report_data", ask.clone()).await?;
    assert_eq!(report["next"], "review_integrity");
    assert_eq!(report["username"], "student");
    assert_eq!(report["level"], "A2_KEY");
    assert_eq!(report["time"]["ending"], "submitted");
    assert!(report["time"]["used"].is_i64(), "{report}");
    let papers: Vec<&str> = (report["papers"].as_array().into_iter().flatten())
        .filter_map(|paper| paper["paper"].as_str())
        .collect();
    assert_eq!(papers, ["Reading", "Listening", "Writing", "Reasoning"]);
    let partial = &report["mistakes"][0];
    let fence = report["fence"].as_str().unwrap_or_default();
    assert_eq!(
        partial["answer"],
        format!("<student-text-{fence}>competing</student-text-{fence}>")
    );
    assert_eq!(
        (&partial["awarded"], &partial["max"]),
        (&json!(1.0), &json!(2.0))
    );
    assert_eq!(report["writing"][0]["subscales"][0]["mark"], 3);

    let flag = json!({ "model_id": MODEL, "test": started.test_id, "student": app.student_id,
                       "expect_name": "student", "signs": [{ "sign": "level_mismatch",
                       "confidence": "low", "evidence": "Writing far above the Reading." }] });
    tool(&app, "flag_student", flag).await?;
    let report = tool(&app, "student_report_data", ask).await?;
    assert_eq!(
        report["claude_flags"][0]["evidence"],
        "Writing far above the Reading."
    );
    assert_ne!(report["next"], "review_integrity");
    let other = json!({ "test_id": started.test_id + 1, "student_id": app.student_id });
    assert!(
        refused(&app, "student_report_data", other)
            .await?
            .contains("no test")
    );
    app.stop().await
}
