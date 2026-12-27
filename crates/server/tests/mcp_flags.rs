//! Integration tests of Claude Code's integrity flags through MCP
//! (`docs/MCP.md`, step 4a): `flag_student` and `withdraw_flag`, their
//! undo, and where the teacher and the other tools see them.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;
mod mcp_client;

use attempt_fixture::Started;
use axum::http::StatusCode;
use common::App;
use mcp_client::{handed_in, marks, refused, tool};
use serde_json::{Value, json};
use server::db;

/// The model id the tests report.
const MODEL: &str = "claude-opus-5-5";

/// The made-up exam's test handed in and its Writing marked through the
/// job tools, so only the review and the feedback are left.
async fn marked(app: &App) -> Result<Started, db::Error> {
    let started = handed_in(app).await?;
    let job = tool(app, "next_ai_job", json!({})).await?["job"].clone();
    assert_eq!(job["kind"], "writing.grade");
    let finish = json!({ "job_id": job["job_id"], "result": marks(3), "model_id": MODEL });
    tool(app, "finish_ai_job", finish).await?;
    Ok(started)
}

/// The `part_id` of the work's first question.
async fn first_part(app: &App, started: &Started) -> Result<i64, db::Error> {
    let work = tool(
        app,
        "student_work",
        json!({ "test_id": started.test_id, "student_id": app.student_id }),
    )
    .await?;
    work["questions"][0]["part_id"]
        .as_i64()
        .ok_or_else(|| "no part_id".into())
}

/// A review of `part` (none: the whole attempt) with `signs`.
fn review(app: &App, started: &Started, part: Option<i64>, signs: &Value) -> Value {
    json!({
        "model_id": MODEL, "test": started.test_id, "student": app.student_id,
        "expect_name": "student", "part": part, "signs": signs,
    })
}

/// One sign of `confidence`.
fn sign(name: &str, confidence: &str) -> Value {
    json!({
        "sign": name, "confidence": confidence,
        "evidence": "Five right answers within 1 s of coming back; peers had none.",
    })
}

/// The `claude_flags` `test_status` shows for the student.
async fn status_flags(app: &App, started: &Started) -> Result<Value, db::Error> {
    let status = tool(app, "test_status", json!({ "test_id": started.test_id })).await?;
    Ok(status["students"][0]
        .get("claude_flags")
        .cloned()
        .unwrap_or_else(|| json!([])))
}

/// The student's row of `pipeline_status`.
async fn pipeline_row(app: &App, started: &Started) -> Result<Value, db::Error> {
    let pipeline = tool(
        app,
        "pipeline_status",
        json!({ "test_id": started.test_id }),
    )
    .await?;
    Ok(pipeline["students"][0].clone())
}

#[tokio::test]
async fn a_whole_review_replaces_a_part_s_flags_and_its_undo_brings_them_back()
-> Result<(), db::Error> {
    let app = App::start().await?;
    let started = marked(&app).await?;
    let part = first_part(&app, &started).await?;
    let signs = json!([sign("answers_known_before_return", "high")]);
    let raised = tool(
        &app,
        "flag_student",
        review(&app, &started, Some(part), &signs),
    )
    .await?;
    assert_eq!(raised["during_test"], false);
    assert_eq!(raised["replaced"], 0);
    let flag = raised["flags"][0]["flag_id"].clone();
    let flags = status_flags(&app, &started).await?;
    assert_eq!(flags[0]["flag_id"], flag);
    assert_eq!(flags[0]["confidence"], "high");
    let row = pipeline_row(&app, &started).await?;
    assert_eq!(
        (row["integrity_reviewed"].clone(), row["next"].clone()),
        (json!(false), json!("review_integrity")),
        "a part is not the whole"
    );

    let whole = tool(
        &app,
        "flag_student",
        review(&app, &started, None, &json!([])),
    )
    .await?;
    assert_eq!(whole["replaced"], 1);
    assert_eq!(status_flags(&app, &started).await?, json!([]));
    let row = pipeline_row(&app, &started).await?;
    assert_eq!(row["integrity_reviewed"], true);
    assert_ne!(row["next"], "review_integrity");

    let undo =
        json!({ "change_id": whole["change_id"], "reason": "Wrong attempt.", "model_id": MODEL });
    tool(&app, "undo_action", undo).await?;
    assert_eq!(status_flags(&app, &started).await?[0]["flag_id"], flag);
    let row = pipeline_row(&app, &started).await?;
    assert_eq!(
        (row["integrity_reviewed"].clone(), row["next"].clone()),
        (json!(false), json!("review_integrity"))
    );
    app.stop().await
}

#[tokio::test]
async fn a_withdrawn_flag_is_gone_until_its_withdrawal_is_undone() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let signs = json!([sign("second_device", "medium")]);
    let raised = tool(&app, "flag_student", review(&app, &started, None, &signs)).await?;
    let flag = raised["flags"][0]["flag_id"].clone();
    let withdraw = json!({ "model_id": MODEL, "flag_id": flag, "reason": "The same phone." });
    let withdrawn = tool(&app, "withdraw_flag", withdraw.clone()).await?;
    assert_eq!(withdrawn["sign"], "second_device");
    assert_eq!(status_flags(&app, &started).await?, json!([]));
    let again = refused(&app, "withdraw_flag", withdraw).await?;
    assert!(again.contains("withdrawn already"), "{again}");

    let undo =
        json!({ "change_id": withdrawn["change_id"], "reason": "It was not.", "model_id": MODEL });
    tool(&app, "undo_action", undo).await?;
    assert_eq!(status_flags(&app, &started).await?[0]["flag_id"], flag);
    app.stop().await
}

#[tokio::test]
async fn only_the_teacher_sees_the_flags() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let signs = json!([sign("pace_inversion", "medium")]);
    tool(&app, "flag_student", review(&app, &started, None, &signs)).await?;
    let behaviour = format!(
        "/api/assignments/{}/students/{}/behaviour",
        started.test_id, app.student_id
    );
    let (status, body, _) = app
        .call("GET", &behaviour, Some(&started.teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["claude_flags"][0]["sign"], "pace_inversion");
    let results = format!("/api/assignments/{}/results", started.test_id);
    let (_, body, _) = app
        .call("GET", &results, Some(&started.teacher), None)
        .await?;
    assert_eq!(body[0]["claude_flag"], "medium");
    let (status, _, _) = app
        .call("GET", &behaviour, Some(&started.student), None)
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn a_review_during_the_test_says_so() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = attempt_fixture::start(&app).await?;
    let signs = json!([sign("silence_then_burst", "low")]);
    let raised = tool(&app, "flag_student", review(&app, &started, None, &signs)).await?;
    assert_eq!(raised["during_test"], true);
    assert_eq!(status_flags(&app, &started).await?[0]["during_test"], true);
    app.stop().await
}

#[tokio::test]
async fn a_wrong_review_is_refused_and_stores_nothing() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let part = first_part(&app, &started).await?;
    let mut wrong_name = review(&app, &started, None, &json!([]));
    wrong_name["expect_name"] = json!("Masha");
    let message = refused(&app, "flag_student", wrong_name).await?;
    assert!(message.contains("not \"Masha\""), "{message}");

    let foreign = review(&app, &started, Some(part + 1000), &json!([]));
    let message = refused(&app, "flag_student", foreign).await?;
    assert!(message.contains("is not a part of this test"), "{message}");

    let mut own_part = sign("other", "low");
    own_part["part"] = json!(part);
    let message = refused(
        &app,
        "flag_student",
        review(&app, &started, Some(part), &json!([own_part])),
    )
    .await?;
    assert!(message.contains("leave its `part` out"), "{message}");

    let twice = json!([sign("other", "low"), sign("other", "high")]);
    let message = refused(&app, "flag_student", review(&app, &started, None, &twice)).await?;
    assert!(message.contains("the same sign twice"), "{message}");

    let reviews: i64 = sqlx::query_scalar("SELECT count(*) FROM integrity_reviews")
        .fetch_one(app.database.pool())
        .await?;
    assert_eq!(reviews, 0);
    app.stop().await
}
