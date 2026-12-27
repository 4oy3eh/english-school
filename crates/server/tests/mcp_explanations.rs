//! Integration tests of `propose_explanation` (`docs/MCP.md`, step 10):
//! Claude Code's explanation of a question stored as a draft in the
//! teacher's review, withdrawn by `undo_action` while unmarked, refused
//! while one waits, once one is approved or not needed, and for wrong
//! inputs.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;
#[allow(
    dead_code,
    reason = "these tests mark no Writing, so `marks` is not read"
)]
mod mcp_client;

use attempt_fixture::{Started, item_id};
use axum::http::StatusCode;
use common::App;
use mcp_client::{handed_in, refused, tool};
use serde_json::{Value, json};
use server::db;

/// The model id the tests report.
const MODEL: &str = "claude-opus-5-5";

/// The word formation gap the made-up test's student answered "competing".
const GAP: &str = "There is a lot of ___.";

/// A short explanation of the word formation gap.
fn texts() -> Value {
    json!({
        "en": "After \"a lot of\" comes a noun: \"competition\". \"Competing\" is a verb form.",
        "uk": "Після \"a lot of\" іде іменник: \"competition\". \"Competing\" — форма дієслова.",
        "ru": "После \"a lot of\" идёт существительное: \"competition\". \"Competing\" — форма глагола.",
    })
}

/// A proposal for item `item` with `texts`.
fn proposal(item: i64, texts: &Value) -> Value {
    json!({
        "model_id": MODEL, "item": item, "length": "short", "texts": texts,
        "reason": "1 of 1 wrote competing: a word form after \"a lot of\".",
    })
}

/// The drafts waiting in the teacher's review.
async fn review(app: &App, started: &Started) -> Result<Vec<Value>, db::Error> {
    let (status, listing, _) = app
        .call("GET", "/api/explanations", Some(&started.teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    Ok(listing["drafts"].as_array().cloned().unwrap_or_default())
}

/// The explanation drafts `inbox` counts to review.
async fn to_review(app: &App) -> Result<Value, db::Error> {
    Ok(tool(app, "inbox", json!({})).await?["explanations"]["to_review"].clone())
}

/// Undoes change `change` of `answer`.
fn undo(answer: &Value) -> Value {
    json!({ "change_id": answer["change_id"], "reason": "Proposed twice.", "model_id": MODEL })
}

#[tokio::test]
async fn a_proposal_waits_for_the_teacher_until_undo_withdraws_it() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let gap = item_id(&started, GAP)?;
    let proposed = tool(&app, "propose_explanation", proposal(gap, &texts())).await?;
    assert_eq!(proposed["place"], "Reading Part 5, question 2");
    assert_eq!(proposed["judged_in"], "en");
    assert!(
        proposed["link"]
            .as_str()
            .is_some_and(|link| link.ends_with("/teacher/explanations"))
    );
    let drafts = review(&app, &started).await?;
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0]["job_id"], proposed["draft_id"]);
    assert_eq!(
        (drafts[0]["ai"].clone(), drafts[0]["model_id"].clone()),
        (json!("done"), json!(MODEL))
    );
    assert_eq!(drafts[0]["texts"], texts());
    assert_eq!(to_review(&app).await?, 1);

    let twice = refused(&app, "propose_explanation", proposal(gap, &texts())).await?;
    assert!(twice.contains("waits for the teacher already"), "{twice}");

    let undone = tool(&app, "undo_action", undo(&proposed)).await?;
    assert_eq!(undone["undone"][0]["kind"], "propose_explanation");
    assert_eq!(review(&app, &started).await?, Vec::<Value>::new());
    assert_eq!(to_review(&app).await?, 0);
    let again = refused(&app, "undo_action", undo(&proposed)).await?;
    assert!(again.contains("undone already"), "{again}");
    let uri = format!("/api/explanations/{}/review", proposed["draft_id"]);
    let body = json!({ "satisfied": true });
    let (status, _, _) = (app.call("PUT", &uri, Some(&started.teacher), Some(body))).await?;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a withdrawn draft is not marked"
    );
    app.stop().await
}

#[tokio::test]
async fn an_approved_explanation_stays_and_is_not_proposed_again() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let gap = item_id(&started, GAP)?;
    let proposed = tool(&app, "propose_explanation", proposal(gap, &texts())).await?;
    let uri = format!("/api/explanations/{}/review", proposed["draft_id"]);
    let body = json!({ "satisfied": true });
    let (status, _, _) = (app.call("PUT", &uri, Some(&started.teacher), Some(body))).await?;
    assert_eq!(status, StatusCode::OK);

    let kept = refused(&app, "undo_action", undo(&proposed)).await?;
    assert!(kept.contains("marked explanation draft"), "{kept}");
    let again = refused(&app, "propose_explanation", proposal(gap, &texts())).await?;
    assert!(again.contains("approved explanation already"), "{again}");
    let exam: i64 = sqlx::query_scalar("SELECT exam_id FROM explanation_jobs")
        .fetch_one(app.database.pool())
        .await?;
    let uri = format!("/api/exams/{exam}/explanations");
    let (status, shown, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shown[0]["texts"], texts(), "the preview shows it");
    app.stop().await
}

#[tokio::test]
async fn not_worth_explaining_is_not_proposed_again() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let gap = item_id(&started, GAP)?;
    let proposed = tool(&app, "propose_explanation", proposal(gap, &texts())).await?;
    let uri = format!("/api/explanations/{}/review", proposed["draft_id"]);
    let body =
        json!({ "satisfied": false, "reason": "not_needed", "comment": "The rule is too easy." });
    let (status, _, _) = (app.call("PUT", &uri, Some(&started.teacher), Some(body))).await?;
    assert_eq!(status, StatusCode::OK);
    let again = refused(&app, "propose_explanation", proposal(gap, &texts())).await?;
    assert!(again.contains("not worth explaining"), "{again}");
    app.stop().await
}

#[tokio::test]
async fn wrong_inputs_say_what_to_change() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let gap = item_id(&started, GAP)?;
    let message = |arguments: Value| refused(&app, "propose_explanation", arguments);
    let unknown = message(proposal(999_999, &texts())).await?;
    assert!(unknown.contains("`student_work` gives"), "{unknown}");
    for prompt in ["The shop opens on ___.", "What does the sign say?"] {
        let item = item_id(&started, prompt)?;
        let left_out = message(proposal(item, &texts())).await?;
        assert!(
            left_out.contains("cannot have an explanation"),
            "{left_out}"
        );
    }
    let long = vec!["word"; 61].join(" ");
    let too_long = message(proposal(
        gap,
        &json!({ "en": long, "uk": long, "ru": long }),
    ))
    .await?;
    assert!(too_long.contains("shorten it"), "{too_long}");
    let mut no_reason = proposal(gap, &texts());
    no_reason["reason"] = json!(" ");
    assert!(message(no_reason).await?.contains("`reason`"));
    let mut no_model = proposal(gap, &texts());
    no_model["model_id"] = json!("");
    assert!(message(no_model).await?.contains("`model_id`"));
    assert_eq!(review(&app, &started).await?, Vec::<Value>::new());
    app.stop().await
}
