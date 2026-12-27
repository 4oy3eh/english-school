//! Integration tests of the MCP server's changes (`docs/MCP.md`, step 3):
//! `check_changes`, `apply_changes` and `undo_action` on the made-up exam,
//! sent as Claude Code sends them.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;
mod mcp_client;

use attempt_fixture::{Started, item_id};
use axum::http::StatusCode;
use common::App;
use mcp_client::{handed_in, marks, refused, tool};
use serde_json::{Value, json};
use server::db;

/// The model id the tests report.
const MODEL: &str = "claude-opus-5-5";

/// The gap answered "competing": 1 mark of 2.
const GAP: &str = "There is a lot of ___.";

/// The Writing task, marked by subscales.
const WRITING: &str = "Write 25 words.";

/// The made-up exam's test handed in and its Writing marked 3 + 3 + 3
/// through the job tools: 12 marks in all.
async fn marked(app: &App) -> Result<Started, db::Error> {
    let started = handed_in(app).await?;
    let job = tool(app, "next_ai_job", json!({})).await?["job"].clone();
    assert_eq!(job["kind"], "writing.grade");
    let finish = json!({ "job_id": job["job_id"], "result": marks(3), "model_id": MODEL });
    tool(app, "finish_ai_job", finish).await?;
    assert_eq!(total(app, &started).await?, 12.0);
    Ok(started)
}

/// The student's total marks at the test.
async fn total(app: &App, started: &Started) -> Result<f64, db::Error> {
    let results = tool(app, "test_results", json!({ "test_id": started.test_id })).await?;
    results["students"][0]["total"]["awarded"]
        .as_f64()
        .ok_or_else(|| "no total".into())
}

/// A batch of `changes`, each with a reason.
fn batch(changes: Vec<Value>) -> Value {
    let changes: Vec<Value> = (changes.into_iter())
        .map(|change| json!({ "reason": "The answer deserves it.", "change": change }))
        .collect();
    json!({ "model_id": MODEL, "changes": changes })
}

/// `set_mark` of `item` of the student's work with `marks`.
fn set_mark(app: &App, started: &Started, item: i64, marks: f64) -> Value {
    json!({
        "kind": "set_mark", "test": started.test_id, "student": app.student_id,
        "expect_name": "student", "item": item, "marks": marks,
    })
}

/// How many changes the journal holds.
async fn journalled(app: &App) -> Result<i64, db::Error> {
    Ok(sqlx::query_scalar("SELECT count(*) FROM mcp_actions")
        .fetch_one(app.database.pool())
        .await?)
}

#[tokio::test]
async fn a_checked_batch_changes_nothing_and_an_applied_one_is_undone() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = marked(&app).await?;
    let mut subscale = set_mark(&app, &started, item_id(&started, WRITING)?, 4.0);
    subscale["subscale"] = json!("content");
    let changes = batch(vec![
        set_mark(&app, &started, item_id(&started, GAP)?, 2.0),
        subscale,
    ]);

    let checked = tool(&app, "check_changes", changes.clone()).await?;
    assert_eq!(
        (checked["applied"].clone(), checked["batch_id"].clone()),
        (json!(false), Value::Null)
    );
    let gap = &checked["changes"][0];
    assert_eq!(gap["before"], json!({ "hand_mark": null, "awarded": 1.0 }));
    assert_eq!(
        gap["after"],
        json!({ "hand_mark": 2.0, "awarded": 2.0, "attempt": started.attempt })
    );
    assert_eq!(gap["change_id"], Value::Null);
    assert_eq!(
        total(&app, &started).await?,
        12.0,
        "a check changes nothing"
    );
    assert_eq!(journalled(&app).await?, 0);

    let applied = tool(&app, "apply_changes", changes).await?;
    assert_eq!(applied["applied"], true);
    assert_eq!(applied["changes"][1]["after"]["hand_mark"], 4);
    assert_eq!(total(&app, &started).await?, 14.0);
    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT u.role FROM mark_overrides o JOIN users u ON u.id = o.teacher_id
         UNION ALL
         SELECT u.role FROM criterion_overrides o JOIN users u ON u.id = o.teacher_id",
    )
    .fetch_all(app.database.pool())
    .await?;
    assert_eq!(
        roles,
        ["assistant", "assistant"],
        "made as Claude Code's account"
    );

    let undo =
        json!({ "batch_id": applied["batch_id"], "reason": "Wrong work.", "model_id": MODEL });
    let undone = tool(&app, "undo_action", undo.clone()).await?;
    assert_eq!(undone["undone"].as_array().map(Vec::len), Some(2));
    assert_eq!(total(&app, &started).await?, 12.0);
    let again = refused(&app, "undo_action", undo).await?;
    assert!(again.contains("was undone already"), "{again}");
    app.stop().await
}

#[tokio::test]
async fn a_wrong_name_refuses_the_whole_batch() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = marked(&app).await?;
    let gap = item_id(&started, GAP)?;
    let mut wrong = set_mark(&app, &started, gap, 0.0);
    wrong["expect_name"] = json!("Masha");

    let message = refused(
        &app,
        "apply_changes",
        batch(vec![set_mark(&app, &started, gap, 2.0), wrong]),
    )
    .await?;
    assert!(message.contains("change 1 (set_mark) refused"), "{message}");
    assert!(
        message.contains(r#"is "student", not "Masha""#),
        "{message}"
    );
    assert!(message.contains("nothing was changed"), "{message}");
    assert_eq!(total(&app, &started).await?, 12.0);
    assert_eq!(journalled(&app).await?, 0);

    let mut no_reason = batch(vec![set_mark(&app, &started, gap, 2.0)]);
    no_reason["changes"][0]["reason"] = json!(" ");
    let message = refused(&app, "apply_changes", no_reason).await?;
    assert!(message.contains("`reason`"), "{message}");
    app.stop().await
}

#[tokio::test]
async fn feedback_is_approved_on_the_current_text_and_undone() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = marked(&app).await?;
    let job = tool(&app, "next_ai_job", json!({})).await?["job"].clone();
    assert_eq!(job["kind"], "attempt.feedback");
    let skills: Vec<Value> = (job["input"]["skills"].as_array().into_iter().flatten())
        .map(|skill| json!({ "skill": skill, "strengths": "Right.", "weaknesses": "Blank." }))
        .collect();
    let text = json!({ "skills": skills, "summary": "Keep reading." });
    let finish = json!({ "job_id": job["job_id"], "result": text, "model_id": MODEL });
    tool(&app, "finish_ai_job", finish).await?;
    let approve = json!({
        "kind": "approve_feedback", "test": started.test_id, "student": app.student_id,
        "expect_name": "student", "feedback": text,
    });

    let stale = batch(vec![
        set_mark(&app, &started, item_id(&started, GAP)?, 2.0),
        approve.clone(),
    ]);
    let message = refused(&app, "apply_changes", stale).await?;
    assert!(
        message.contains("change 1 (approve_feedback) refused"),
        "{message}"
    );
    assert!(message.contains("attempt.feedback"), "{message}");

    let applied = tool(&app, "apply_changes", batch(vec![approve])).await?;
    let change = &applied["changes"][0];
    assert_eq!(change["before"]["approved"], Value::Null);
    assert_eq!(change["after"]["approved"]["summary"], "Keep reading.");
    let undo =
        json!({ "change_id": change["change_id"], "reason": "Too early.", "model_id": MODEL });
    tool(&app, "undo_action", undo).await?;
    let approvals: i64 = sqlx::query_scalar("SELECT count(*) FROM feedback_approvals")
        .fetch_one(app.database.pool())
        .await?;
    assert_eq!(approvals, 0);
    app.stop().await
}

#[tokio::test]
async fn minutes_up_to_an_hour_are_given_and_never_taken_back() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let give = |minutes: u16| {
        batch(vec![json!({
            "kind": "give_time", "test": started.test_id, "student": app.student_id,
            "expect_name": "student", "minutes": minutes,
        })])
    };
    let message = refused(&app, "apply_changes", give(61)).await?;
    assert!(message.contains("1 to 60"), "{message}");

    let applied = tool(&app, "apply_changes", give(10)).await?;
    let change = &applied["changes"][0];
    assert_eq!(change["undoable"], false);
    assert_eq!(change["after"]["minutes_given"], 10);
    let undo =
        json!({ "change_id": change["change_id"], "reason": "Too much.", "model_id": MODEL });
    let message = refused(&app, "undo_action", undo).await?;
    assert!(message.contains("cannot be undone"), "{message}");
    app.stop().await
}

#[tokio::test]
async fn a_new_student_and_group_members_are_added_and_undone() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let group = json!({ "name": "Tuesday A2", "level": "A2_KEY", "student_ids": [] });
    let (status, created, _) = app
        .call("POST", "/api/groups", Some(&started.teacher), Some(group))
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    let group = created["id"].clone();
    let student = json!({ "student": app.student_id, "expect_name": "Student" });
    let changes = batch(vec![
        json!({ "kind": "add_student", "name": "Student K", "groups": [group], "tests": [started.test_id] }),
        json!({ "kind": "set_group_students", "group": group, "add": [student] }),
    ]);

    let checked = tool(&app, "check_changes", changes.clone()).await?;
    assert_eq!(checked["changes"][0]["similar_names"], json!(["student"]));
    let applied = tool(&app, "apply_changes", changes).await?;
    let members = tool(&app, "list_students", json!({ "group_id": group })).await?;
    let names: Vec<&str> = (members["students"].as_array().into_iter().flatten())
        .filter_map(|each| each["username"].as_str())
        .collect();
    assert_eq!(names, ["student", "Student K"]);

    let joined = batch(vec![json!({
        "kind": "set_test_students", "test": started.test_id, "remove": [student],
    })]);
    let message = refused(&app, "apply_changes", joined).await?;
    assert!(message.contains("joined the test"), "{message}");

    let undo = json!({ "batch_id": applied["batch_id"], "reason": "A typo.", "model_id": MODEL });
    tool(&app, "undo_action", undo).await?;
    let accounts: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE username = 'Student K'")
            .fetch_one(app.database.pool())
            .await?;
    assert_eq!(accounts, 0);
    let members = tool(&app, "list_students", json!({ "group_id": group })).await?;
    assert_eq!(members["students"], json!([]));
    app.stop().await
}

#[tokio::test]
async fn an_undo_is_refused_once_the_teacher_changed_the_mark() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = marked(&app).await?;
    let gap = item_id(&started, GAP)?;
    let applied = tool(
        &app,
        "apply_changes",
        batch(vec![set_mark(&app, &started, gap, 2.0)]),
    )
    .await?;
    let uri = format!(
        "/api/assignments/{}/students/{}/marks/{gap}",
        started.test_id, app.student_id
    );
    let body = json!({ "awarded": 0.0 });
    let (status, _, _) = app
        .call("PUT", &uri, Some(&started.teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::OK);

    let change = applied["changes"][0]["change_id"].clone();
    let undo = json!({ "change_id": change, "reason": "Wrong item.", "model_id": MODEL });
    let message = refused(&app, "undo_action", undo).await?;
    assert!(message.contains("changed since"), "{message}");
    assert_eq!(total(&app, &started).await?, 11.0, "the teacher's 0 stays");
    app.stop().await
}
