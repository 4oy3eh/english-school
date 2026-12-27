//! Integration tests of the MCP server's changes of step 7
//! (`docs/MCP.md`): `reset_attempt`, `free_student_name` and
//! `unlock_student` on the made-up exam, sent as Claude Code sends them,
//! and the teacher's reset route.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;
mod mcp_client;

use attempt_fixture::{Started, item_id};
use axum::http::StatusCode;
use common::App;
use mcp_client::{handed_in, refused, tool};
use serde_json::{Value, json};
use server::db;

/// The model id the tests report.
const MODEL: &str = "claude-opus-5-5";

/// The gap answered "competing".
const GAP: &str = "There is a lot of ___.";

/// A batch of `change` with a reason.
fn batch(change: &Value) -> Value {
    json!({
        "model_id": MODEL,
        "changes": [{ "reason": "The student's tablet broke mid-test.", "change": change }],
    })
}

/// `reset_attempt` of the student's attempt at the test.
fn reset(app: &App, started: &Started) -> Value {
    json!({
        "kind": "reset_attempt", "test": started.test_id,
        "student": app.student_id, "expect_name": "student",
    })
}

/// An undo of `change_id`.
fn undo(change_id: &Value) -> Value {
    json!({ "change_id": change_id, "reason": "Reset by mistake.", "model_id": MODEL })
}

/// The status of the student's read of attempt `attempt`.
async fn read_status(app: &App, started: &Started, attempt: i64) -> Result<StatusCode, db::Error> {
    let uri = format!("/api/my/attempts/{attempt}");
    let (status, _, _) = app.call("GET", &uri, Some(&started.student), None).await?;
    Ok(status)
}

/// How many results rows the teacher's results table has, and whether the
/// student's row has an attempt.
async fn results_row(app: &App, started: &Started) -> Result<(usize, bool), db::Error> {
    let uri = format!("/api/assignments/{}/results", started.test_id);
    let (status, body, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body.as_array().ok_or("no students")?;
    let started_row = rows.iter().any(|row| !row["attempt"].is_null());
    Ok((rows.len(), started_row))
}

/// The student's answer to the gap in `work`, as `student_work` gives it.
fn gap_answer(work: &Value) -> String {
    (work["questions"].as_array().into_iter().flatten())
        .find(|question| {
            question["question"]
                .as_str()
                .is_some_and(|text| text.contains("lot of"))
        })
        .and_then(|question| question["answer"].as_str())
        .unwrap_or_default()
        .to_owned()
}

#[tokio::test]
async fn a_replaced_attempt_stays_readable_but_takes_nothing() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let checked = tool(&app, "check_changes", batch(&reset(&app, &started))).await?;
    assert_eq!(checked["applied"], false);
    assert_eq!(
        read_status(&app, &started, started.attempt).await?,
        StatusCode::OK
    );
    let applied = tool(&app, "apply_changes", batch(&reset(&app, &started))).await?;
    let change = &applied["changes"][0];
    assert_eq!(change["undoable"], true, "{change}");
    assert!(
        change["what"]
            .as_str()
            .is_some_and(|what| what.contains("replaced"))
    );
    // Gone for its student, kept for the teacher.
    assert_eq!(
        read_status(&app, &started, started.attempt).await?,
        StatusCode::NOT_FOUND
    );
    let path = format!("answers/{}", item_id(&started, GAP)?);
    let save = json!({ "answer": "late", "revision": 9 });
    let status = attempt_fixture::send(&app, &started, "PUT", &path, Some(save)).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(results_row(&app, &started).await?, (1, false));
    let work = json!({ "test_id": started.test_id, "student_id": app.student_id });
    let message = refused(&app, "student_work", work.clone()).await?;
    assert!(message.contains("was reset"), "{message}");
    let mut old = work;
    old["attempt"] = json!(started.attempt);
    let old_work = tool(&app, "student_work", old).await?;
    assert_eq!(old_work["replaced"], true);
    assert!(gap_answer(&old_work).contains("competing"), "{old_work}");
    app.stop().await
}

#[tokio::test]
async fn the_student_starts_again_with_the_only_current_attempt() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let applied = tool(&app, "apply_changes", batch(&reset(&app, &started))).await?;
    let (status, attempt) =
        assignment_fixture::join(&app, &started.student, started.test_id).await?;
    assert_eq!(status, StatusCode::CREATED);
    assert_ne!(attempt.as_i64(), Some(started.attempt));
    let work = json!({ "test_id": started.test_id, "student_id": app.student_id });
    let new_work = tool(&app, "student_work", work).await?;
    assert_eq!(new_work["attempt"], attempt);
    assert_eq!(gap_answer(&new_work), "(blank)");
    assert_eq!(new_work["replaced_attempts"][0]["attempt"], started.attempt);
    assert_eq!(results_row(&app, &started).await?, (1, true));
    let test = tool(&app, "test_status", json!({ "test_id": started.test_id })).await?;
    assert_eq!(test["students"].as_array().map(Vec::len), Some(1), "{test}");
    let change_id = &applied["changes"][0]["change_id"];
    let message = refused(&app, "undo_action", undo(change_id)).await?;
    assert!(message.contains("started a new attempt since"), "{message}");
    app.stop().await
}

#[tokio::test]
async fn a_replaced_attempt_is_marked_by_the_key_but_gets_no_ai_job() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = attempt_fixture::start(&app).await?;
    attempt_fixture::save(&app, &started, GAP, "competing", 1).await?;
    attempt_fixture::save(&app, &started, "Write 25 words.", "Dear Ann, see you.", 1).await?;
    tool(&app, "apply_changes", batch(&reset(&app, &started))).await?;
    // Its time runs out.
    sqlx::query("UPDATE exam_attempts SET started_at = now() - interval '4 hours' WHERE id = $1")
        .bind(started.attempt)
        .execute(app.database.pool())
        .await?;
    let old = json!({
        "test_id": started.test_id, "student_id": app.student_id, "attempt": started.attempt,
    });
    let work = tool(&app, "student_work", old).await?;
    assert_eq!(work["marked"], true, "{work}");
    let events: i64 =
        sqlx::query_scalar("SELECT count(*) FROM answer_events WHERE attempt_id = $1")
            .bind(started.attempt)
            .fetch_one(app.database.pool())
            .await?;
    assert!(events > 0);
    assert_eq!(
        tool(&app, "next_ai_job", json!({})).await?["job"],
        Value::Null
    );
    app.stop().await
}

#[tokio::test]
async fn a_reset_is_undone_while_the_student_has_not_started_again() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = attempt_fixture::start(&app).await?;
    let applied = tool(&app, "apply_changes", batch(&reset(&app, &started))).await?;
    let undone = tool(
        &app,
        "undo_action",
        undo(&applied["changes"][0]["change_id"]),
    )
    .await?;
    assert_eq!(
        undone["undone"].as_array().map(Vec::len),
        Some(1),
        "{undone}"
    );
    assert_eq!(
        read_status(&app, &started, started.attempt).await?,
        StatusCode::OK
    );
    let (status, attempt) =
        assignment_fixture::join(&app, &started.student, started.test_id).await?;
    assert_eq!(
        (status, attempt.as_i64()),
        (StatusCode::OK, Some(started.attempt))
    );
    app.stop().await
}

#[tokio::test]
async fn a_reset_is_refused_unless_the_student_could_start_again() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = attempt_fixture::start(&app).await?;
    let mut nobody = reset(&app, &started);
    nobody["student"] = json!(app.student_id + 1);
    nobody["expect_name"] = json!("other");
    let message = refused(&app, "check_changes", batch(&nobody)).await?;
    assert!(message.contains("has not started"), "{message}");
    sqlx::query("UPDATE assignments SET closes_at = now() - interval '1 minute' WHERE id = $1")
        .bind(started.test_id)
        .execute(app.database.pool())
        .await?;
    let message = refused(&app, "apply_changes", batch(&reset(&app, &started))).await?;
    assert!(message.contains("could not start again"), "{message}");
    assert_eq!(
        read_status(&app, &started, started.attempt).await?,
        StatusCode::OK
    );
    app.stop().await
}

#[tokio::test]
async fn an_undo_of_a_mark_never_lands_on_the_new_attempt() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let mark = json!({
        "kind": "set_mark", "test": started.test_id, "student": app.student_id,
        "expect_name": "student", "item": item_id(&started, GAP)?, "marks": 2.0,
    });
    let applied = tool(&app, "apply_changes", batch(&mark)).await?;
    assert_eq!(applied["changes"][0]["after"]["attempt"], started.attempt);
    tool(&app, "apply_changes", batch(&reset(&app, &started))).await?;
    assignment_fixture::join(&app, &started.student, started.test_id).await?;
    let message = refused(
        &app,
        "undo_action",
        undo(&applied["changes"][0]["change_id"]),
    )
    .await?;
    assert!(message.contains("reset since"), "{message}");
    app.stop().await
}

#[tokio::test]
async fn the_teacher_resets_through_the_route() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = attempt_fixture::start(&app).await?;
    let uri = format!(
        "/api/assignments/{}/students/{}/reset",
        started.test_id, app.student_id
    );
    let (status, _, _) = app.call("POST", &uri, Some(&started.student), None).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = app.call("POST", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = app.call("POST", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let by: Option<i64> = sqlx::query_scalar("SELECT replaced_by FROM exam_attempts WHERE id = $1")
        .bind(started.attempt)
        .fetch_one(app.database.pool())
        .await?;
    assert_eq!(by, Some(app.teacher_id));
    app.stop().await
}

/// The student's account in the teacher's list of students.
async fn account(app: &App, teacher: &str, name: &str) -> Result<Value, db::Error> {
    let (status, body, _) = app
        .call("GET", "/api/students", Some(teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    (body.as_array().into_iter().flatten())
        .find(|student| student["username"] == name)
        .cloned()
        .ok_or_else(|| format!("no student {name}").into())
}

#[tokio::test]
async fn a_freed_name_ends_the_sessions_and_is_never_undone() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let session = app.login("student").await?;
    let free = json!({
        "kind": "free_student_name", "student": app.student_id, "expect_name": "student",
    });
    tool(&app, "check_changes", batch(&free)).await?;
    assert_eq!(
        account(&app, &teacher, "student").await?["has_password"],
        true
    );
    let applied = tool(&app, "apply_changes", batch(&free)).await?;
    let change = &applied["changes"][0];
    assert_eq!(change["undoable"], false);
    assert_eq!(change["before"], json!({ "password": true }));
    assert_eq!(
        account(&app, &teacher, "student").await?["has_password"],
        false
    );
    let (status, _, _) = app.call("GET", "/api/me", Some(&session), None).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let message = refused(&app, "undo_action", undo(&change["change_id"])).await?;
    assert!(message.contains("cannot be undone"), "{message}");
    app.stop().await
}

#[tokio::test]
async fn a_login_wait_is_lifted_only_once_the_batch_is_applied() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    // Ten failed logins in a row, with a password that is not the account's.
    let guess = common::PASSWORD.to_uppercase();
    let wrong = json!({ "username": "other", "password": guess });
    for _ in 0..10 {
        app.call("POST", "/api/login", None, Some(wrong.clone()))
            .await?;
    }
    assert_eq!(account(&app, &teacher, "other").await?["locked"], true);
    let other = app.student_id + 1;
    let unlock = json!({ "kind": "unlock_student", "student": other, "expect_name": "other" });
    let checked = tool(&app, "check_changes", batch(&unlock)).await?;
    assert_eq!(checked["changes"][0]["before"], json!({ "locked": true }));
    assert_eq!(account(&app, &teacher, "other").await?["locked"], true);
    let applied = tool(&app, "apply_changes", batch(&unlock)).await?;
    assert_eq!(applied["changes"][0]["undoable"], false);
    assert_eq!(account(&app, &teacher, "other").await?["locked"], false);
    app.login("other").await?;
    app.stop().await
}
