//! Integration tests of the key's check through MCP (`docs/MCP.md`, step
//! 5): `key_mismatches`, `propose_key_answer` and its undo, where
//! `pipeline_status` and `inbox` show them, and the teacher's list of
//! proposals with its approval (through "add this answer to the key") and
//! rejection.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;
mod mcp_client;

use assignment_fixture::{create, join, open_test, published_exam};
use attempt_fixture::{Started, item_id, save, send};
use axum::http::StatusCode;
use common::App;
use mcp_client::{refused, tool};
use serde_json::{Value, json};
use server::db;

/// The model id the tests report.
const MODEL: &str = "claude-opus-5-5";

/// The gap the students answer "Tues" to; the key has "Tuesday".
const GAP: &str = "The shop opens on ___.";

/// The made-up exam's test for "student" and "other", both handed in
/// with `answers` (the student's, the other's) to [`GAP`]; the student's
/// start and the other's id.
async fn both_handed_in(app: &App, answers: [&str; 2]) -> Result<(Started, i64), db::Error> {
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(app, &teacher).await?;
    let other_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = 'other'")
        .fetch_one(app.database.pool())
        .await?;
    let body = open_test(app, exam_id, &[app.student_id, other_id]).await?;
    let test_id = create(app, &teacher, body).await?;
    let mut first = None;
    for (username, answer) in ["student", "other"].into_iter().zip(answers) {
        let student = app.login(username).await?;
        let (status, attempt) = join(app, &student, test_id).await?;
        assert_eq!(status, StatusCode::CREATED);
        let attempt = attempt.as_i64().ok_or("no attempt id")?;
        let uri = format!("/api/my/attempts/{attempt}");
        let (_, view, _) = app.call("GET", &uri, Some(&student), None).await?;
        let started = Started {
            teacher: teacher.clone(),
            student,
            test_id,
            attempt,
            view,
        };
        save(app, &started, GAP, answer, 1).await?;
        let submitted = send(app, &started, "POST", "submit", None).await?;
        assert_eq!(submitted, StatusCode::OK);
        first.get_or_insert(started);
    }
    Ok((first.ok_or("no student")?, other_id))
}

/// A key check of the student's test with `proposals`.
fn check(started: &Started, proposals: &Value) -> Value {
    json!({ "model_id": MODEL, "test": started.test_id, "proposals": proposals })
}

/// One proposal of `answer` to [`GAP`].
fn proposal(started: &Started, answer: &str) -> Result<Value, db::Error> {
    Ok(json!({
        "item": item_id(started, GAP)?, "answer": answer,
        "reason": "An abbreviation of the day the recording says.",
    }))
}

/// The row of `username` in `pipeline_status`.
async fn row(app: &App, started: &Started, username: &str) -> Result<Value, db::Error> {
    let pipeline = tool(
        app,
        "pipeline_status",
        json!({ "test_id": started.test_id }),
    )
    .await?;
    (pipeline["students"].as_array().into_iter().flatten())
        .find(|row| row["username"] == username)
        .cloned()
        .ok_or_else(|| format!("no row of {username}").into())
}

/// The teacher's waiting proposals of the test.
async fn listed(app: &App, started: &Started) -> Result<Value, db::Error> {
    let uri = format!("/api/assignments/{}/key-proposals", started.test_id);
    let (status, body, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(body)
}

/// The teacher approves or rejects (`act`) proposal `id`.
async fn decide(
    app: &App,
    started: &Started,
    id: &Value,
    act: &str,
) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!(
        "/api/assignments/{}/key-proposals/{id}/{act}",
        started.test_id
    );
    let (status, body, _) = app.call("POST", &uri, Some(&started.teacher), None).await?;
    Ok((status, body))
}

/// The wrong answers to [`GAP`] in the answer of `key_mismatches`.
fn shop_answers(found: &Value) -> Value {
    (found["gaps"].as_array().into_iter().flatten())
        .find(|gap| {
            gap["question"]
                .as_str()
                .is_some_and(|text| text.contains("shop opens"))
        })
        .map_or(Value::Null, |gap| gap["answers"].clone())
}

/// The wrong answers `key_mismatches` gives to [`GAP`].
async fn gap_answers(app: &App, started: &Started) -> Result<Value, db::Error> {
    let found = tool(app, "key_mismatches", json!({ "test_id": started.test_id })).await?;
    Ok(shop_answers(&found))
}

/// The teacher approves the first proposal of `made` (a check of the
/// student's test where "student" and the other, `other_id`, gave the
/// same answer): both get the mark, the list empties, and the check can no
/// longer be undone.
async fn approved_for_both(
    app: &App,
    started: &Started,
    other_id: i64,
    made: &Value,
) -> Result<(), db::Error> {
    let id = made["proposals"][0]["proposal_id"].clone();
    let (status, approved) = decide(app, started, &id, "approve").await?;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["students"], 2);
    assert_eq!(listed(app, started).await?, json!([]));
    assert_eq!(
        gap_answers(app, started).await?,
        Value::Null,
        "marked by the teacher now"
    );
    let marks: Vec<f64> = sqlx::query_scalar(
        "SELECT o.awarded FROM mark_overrides o JOIN exam_attempts t ON t.id = o.attempt_id
         WHERE t.assignment_id = $1 AND t.student_id = ANY($2)",
    )
    .bind(started.test_id)
    .bind([app.student_id, other_id])
    .fetch_all(app.database.pool())
    .await?;
    assert_eq!(marks, vec![1.0, 1.0]);
    let (status, again) = decide(app, started, &id, "approve").await?;
    assert_eq!(
        (status, again["code"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("decided"))
    );
    let undo =
        json!({ "change_id": made["change_id"], "reason": "Wrong test.", "model_id": MODEL });
    let kept = refused(app, "undo_action", undo).await?;
    assert!(kept.contains("decided"), "{kept}");
    Ok(())
}

/// Proposal `id` (of "tues", given by both students) shows in
/// `pipeline_status`, `inbox` and the teacher's list.
async fn waits_everywhere(app: &App, started: &Started, id: &Value) -> Result<(), db::Error> {
    let student = row(app, started, "student").await?;
    assert_eq!(
        (
            student["key_checked"].clone(),
            student["key_proposals_waiting"].clone()
        ),
        (json!(true), json!(1))
    );
    let inbox = tool(app, "inbox", json!({})).await?;
    assert_eq!(inbox["tests"][0]["key_proposals"][0]["proposal_id"], *id);
    let list = listed(app, started).await?;
    assert_eq!(
        (
            list[0]["answer"].clone(),
            list[0]["students"].clone(),
            list[0]["key"].clone()
        ),
        (json!("tues"), json!(2), json!("Tuesday"))
    );
    Ok(())
}

#[tokio::test]
async fn a_proposal_waits_for_the_teacher_and_its_approval_marks_everyone() -> Result<(), db::Error>
{
    let app = App::start().await?;
    let (started, other_id) = both_handed_in(&app, ["Tues", " tues "]).await?;
    let found = tool(
        &app,
        "key_mismatches",
        json!({ "test_id": started.test_id }),
    )
    .await?;
    let fence = found["fence"].as_str().ok_or("no fence")?.to_owned();
    let answers = shop_answers(&found);
    assert_eq!(answers[0]["count"], 2, "case and spaces aside: {answers}");
    assert_eq!(answers[0]["students"], json!(["other", "student"]));
    assert_eq!(
        answers[0]["answer"],
        format!("<student-text-{fence}>tues</student-text-{fence}>")
    );
    assert_eq!(row(&app, &started, "student").await?["key_checked"], false);

    let wrong = refused(
        &app,
        "propose_key_answer",
        check(&started, &json!([proposal(&started, "Wed")?])),
    )
    .await?;
    assert!(wrong.contains("no student"), "{wrong}");
    let made = tool(
        &app,
        "propose_key_answer",
        check(&started, &json!([proposal(&started, "tues")?])),
    )
    .await?;
    assert_eq!(made["proposals"][0]["students"], 2);
    let id = made["proposals"][0]["proposal_id"].clone();
    let twice = refused(
        &app,
        "propose_key_answer",
        check(&started, &json!([proposal(&started, "TUES")?])),
    )
    .await?;
    assert!(twice.contains("waits for the teacher"), "{twice}");
    waits_everywhere(&app, &started, &id).await?;
    approved_for_both(&app, &started, other_id, &made).await?;
    app.stop().await
}

#[tokio::test]
async fn a_rejected_answer_is_not_proposed_again_and_an_undo_withdraws() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (started, _) = both_handed_in(&app, ["Tues", "Tue"]).await?;
    let made = tool(
        &app,
        "propose_key_answer",
        check(&started, &json!([proposal(&started, "Tues")?])),
    )
    .await?;
    let id = made["proposals"][0]["proposal_id"].clone();
    assert_eq!(
        decide(&app, &started, &id, "reject").await?.0,
        StatusCode::NO_CONTENT
    );
    let (status, again) = decide(&app, &started, &id, "reject").await?;
    assert_eq!(
        (status, again["code"].clone()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("decided"))
    );
    assert_eq!(
        decide(&app, &started, &json!(999_999), "reject").await?.0,
        StatusCode::NOT_FOUND
    );
    let answers = gap_answers(&app, &started).await?;
    let tues = (answers.as_array().into_iter().flatten())
        .find(|answer| answer["proposal"]["proposal_id"] == id)
        .ok_or("no proposal state")?;
    assert_eq!(tues["proposal"]["status"], "rejected");
    let twice = refused(
        &app,
        "propose_key_answer",
        check(&started, &json!([proposal(&started, "tues")?])),
    )
    .await?;
    assert!(twice.contains("rejected"), "{twice}");

    let made = tool(
        &app,
        "propose_key_answer",
        check(&started, &json!([proposal(&started, "Tue")?])),
    )
    .await?;
    assert_eq!(
        listed(&app, &started).await?.as_array().map(Vec::len),
        Some(1)
    );
    let undo =
        json!({ "change_id": made["change_id"], "reason": "Wrong test.", "model_id": MODEL });
    tool(&app, "undo_action", undo).await?;
    assert_eq!(listed(&app, &started).await?, json!([]));
    app.stop().await
}

#[tokio::test]
async fn an_empty_check_counts_and_a_wrong_item_is_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (started, _) = both_handed_in(&app, ["Tues", "Tues"]).await?;
    let choice = item_id(&started, "What does the sign say?")?;
    let not_gap = json!([{ "item": choice, "answer": "A", "reason": "Because." }]);
    let message = refused(&app, "propose_key_answer", check(&started, &not_gap)).await?;
    assert!(message.contains("not a gap"), "{message}");
    let stranger = json!([{ "item": 999_999, "answer": "Tues", "reason": "Because." }]);
    let message = refused(&app, "propose_key_answer", check(&started, &stranger)).await?;
    assert!(message.contains("key_mismatches"), "{message}");

    tool(&app, "propose_key_answer", check(&started, &json!([]))).await?;
    let student = row(&app, &started, "student").await?;
    assert_eq!(student["key_checked"], true);
    assert!(student.get("key_proposals_waiting").is_none(), "{student}");
    app.stop().await
}
