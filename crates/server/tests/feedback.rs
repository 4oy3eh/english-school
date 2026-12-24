//! Integration tests of the feedback by skill on a work (step 4.2b) with
//! fake providers: queued once the work is fully marked, approved by the
//! teacher for the report, stale once a mark changed and asked again, and
//! failed on every provider then asked again, in the school's language.
//! What the AI is shown, the prompt and the check of a result are tested
//! in `src/results/feedback_tests.rs`.

mod ai_fixture;
mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;

use ai_fixture::{Marker, order, run};
use attempt_fixture::{Started, item_id, save, send, start};
use axum::http::StatusCode;
use common::App;
use serde_json::{Value, json};
use server::{ai::provider::ProviderName, db};

/// The single choice of the test exam; "B" is right.
const CHOICE: &str = "What does the sign say?";

/// The skills of the test exam's work, in exam order: the blank writing
/// task counts with 0.
const SKILLS: [&str; 4] = ["reading", "listening", "writing", "use_of_english"];

/// Starts the test, answers the choice right and submits: every question
/// that counts has its marks, the blank ones 0.
async fn answer_and_submit(app: &App) -> Result<Started, db::Error> {
    let started = start(app).await?;
    save(app, &started, CHOICE, "B", 1).await?;
    assert_eq!(
        send(app, &started, "POST", "submit", None).await?,
        StatusCode::OK
    );
    Ok(started)
}

/// The feedback block of the student's work for the teacher.
async fn feedback(app: &App, started: &Started) -> Result<Value, db::Error> {
    let uri = format!(
        "/api/assignments/{}/students/{}/work",
        started.test_id, app.student_id
    );
    let (status, work, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(work["feedback"].clone())
}

/// Sends `method` to the work's `path` (`feedback`, `feedback/ai`,
/// `marks/<id>`) with `body` as the teacher; the status and the feedback.
async fn change(
    app: &App,
    started: &Started,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!(
        "/api/assignments/{}/students/{}/{path}",
        started.test_id, app.student_id
    );
    let (status, work, _) = app.call(method, &uri, Some(&started.teacher), body).await?;
    Ok((status, work["feedback"].clone()))
}

/// Feedback on the work's skills with `summary`.
fn text(summary: &str) -> Value {
    json!({
        "skills": SKILLS.map(|skill| json!({
            "skill": skill, "strengths": "Part 1 right.", "weaknesses": "Part 2 blank.",
        })),
        "summary": summary,
    })
}

/// The feedback jobs of the attempt, oldest first: input, and whether a
/// teacher asked for it.
async fn jobs(app: &App, started: &Started) -> Result<Vec<(Value, bool)>, db::Error> {
    Ok(sqlx::query_as(
        "SELECT j.input, f.asked_by IS NOT NULL FROM feedback_jobs f
         JOIN ai_jobs j ON j.id = f.job_id WHERE f.attempt_id = $1 ORDER BY j.id",
    )
    .bind(started.attempt)
    .fetch_all(app.database.pool())
    .await?)
}

#[tokio::test]
async fn a_marked_work_gets_feedback_the_teacher_approves_for_the_report() -> Result<(), db::Error>
{
    let app = App::start().await?;
    order(app.database.pool(), &[ProviderName::OpenAi]).await?;
    let started = answer_and_submit(&app).await?;
    let queued = jobs(&app, &started).await?;
    assert_eq!(queued.len(), 1, "queued at the grading");
    let (input, asked) = &queued[0];
    assert_eq!((input["skills"].clone(), *asked), (json!(SKILLS), false));
    assert_eq!(input["language"], "en");
    let prompt = input["prompt"].as_str().unwrap_or_default();
    assert!(
        prompt.contains("answer: Closed | key: Closed | 1 of 1"),
        "{prompt}"
    );
    let block = feedback(&app, &started).await?;
    assert_eq!(
        (block["complete"].clone(), block["ai"].clone()),
        (json!(true), json!("queued"))
    );

    let openai = Marker::writer(ProviderName::OpenAi, Some("A solid work."));
    assert_eq!(run(&app, &openai).await?, 1);
    let block = feedback(&app, &started).await?;
    assert_eq!(
        (block["ai"].clone(), block["model_id"].clone()),
        (json!("done"), json!("openai-model"))
    );
    assert_eq!(block["draft"]["summary"], "A solid work.");
    assert_eq!(
        (block["stale"].clone(), block["approved"].clone()),
        (json!(false), Value::Null),
        "not in the report until approved"
    );

    approve_edited(&app, &started).await?;
    let (status, _) = change(&app, &started, "POST", "feedback/ai", None).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "the text holds");
    app.stop().await
}

/// The teacher's text missing skills is refused; an edited one is approved
/// (trimmed) and the AI's draft stays beside it.
async fn approve_edited(app: &App, started: &Started) -> Result<(), db::Error> {
    let (status, _) = change(
        app,
        started,
        "PUT",
        "feedback",
        Some(json!({
            "skills": [{ "skill": "reading", "strengths": "x", "weaknesses": "y" }],
            "summary": "Too few skills.",
        })),
    )
    .await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let edited = Some(text("  Edited by the teacher. "));
    let (status, block) = change(app, started, "PUT", "feedback", edited).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(block["approved"]["summary"], "Edited by the teacher.");
    assert_eq!(
        block["draft"]["summary"], "A solid work.",
        "the AI's text stays"
    );
    Ok(())
}

#[tokio::test]
async fn a_changed_mark_makes_the_feedback_stale_until_the_teacher_asks_again()
-> Result<(), db::Error> {
    let app = App::start().await?;
    order(app.database.pool(), &[ProviderName::OpenAi]).await?;
    let started = answer_and_submit(&app).await?;
    let openai = Marker::writer(ProviderName::OpenAi, Some("A solid work."));
    run(&app, &openai).await?;
    change(&app, &started, "PUT", "feedback", Some(text("Approved."))).await?;

    let choice = item_id(&started, CHOICE)?;
    let zero = Some(json!({ "awarded": 0.0 }));
    let (status, block) = change(&app, &started, "PUT", &format!("marks/{choice}"), zero).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (block["stale"].clone(), block["approved"].clone()),
        (json!(true), Value::Null),
        "out of the report"
    );
    assert_eq!(jobs(&app, &started).await?.len(), 1, "no new job by itself");
    let (status, _) = change(&app, &started, "PUT", "feedback", Some(text("Again."))).await?;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "stale: not approved"
    );

    let (status, block) = change(&app, &started, "POST", "feedback/ai", None).await?;
    assert_eq!(
        (status, block["ai"].clone()),
        (StatusCode::OK, json!("queued"))
    );
    let (status, _) = change(&app, &started, "POST", "feedback/ai", None).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "a job is queued");
    let queued = jobs(&app, &started).await?;
    assert_eq!(queued.len(), 2);
    assert!(queued[1].1, "asked by the teacher");
    let prompt = queued[1].0["prompt"].as_str().unwrap_or_default();
    assert!(
        prompt.contains("answer: Closed | key: Closed | 0 of 1"),
        "{prompt}"
    );
    run(&app, &openai).await?;
    let block = feedback(&app, &started).await?;
    assert_eq!(
        (block["ai"].clone(), block["stale"].clone()),
        (json!("done"), json!(false))
    );
    app.stop().await
}

#[tokio::test]
async fn a_failed_feedback_is_asked_again_in_the_schools_language() -> Result<(), db::Error> {
    let app = App::start().await?;
    order(app.database.pool(), &[ProviderName::OpenAi]).await?;
    let teacher = app.login("teacher").await?;
    let russian = Some(json!({ "language": "ru" }));
    let uri = "/api/ai/feedback-language";
    let (status, _, _) = app.call("PUT", uri, Some(&teacher), russian).await?;
    assert_eq!(status, StatusCode::OK);
    let (_, setting, _) = app.call("GET", uri, Some(&teacher), None).await?;
    assert_eq!(setting, json!({ "language": "ru" }));

    let started = answer_and_submit(&app).await?;
    let down = Marker::writer(ProviderName::OpenAi, None);
    run(&app, &down).await?;
    let block = feedback(&app, &started).await?;
    assert_eq!(
        (block["ai"].clone(), block["error"].clone()),
        (json!("failed"), json!("openai is down"))
    );
    assert_eq!(block["language"], "ru");
    let (status, _) = change(&app, &started, "PUT", "feedback", Some(text("x"))).await?;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "nothing to approve"
    );

    let (status, block) = change(&app, &started, "POST", "feedback/ai", None).await?;
    assert_eq!(
        (status, block["ai"].clone()),
        (StatusCode::OK, json!("queued"))
    );
    let queued = jobs(&app, &started).await?;
    let prompt = queued[1].0["prompt"].as_str().unwrap_or_default();
    assert!(prompt.contains("Write in Russian"), "{prompt}");
    run(
        &app,
        &Marker::writer(ProviderName::OpenAi, Some("Хорошая работа.")),
    )
    .await?;
    let block = feedback(&app, &started).await?;
    assert_eq!(block["draft"]["summary"], "Хорошая работа.");
    assert_eq!(down.feedback_calls(), 1);
    app.stop().await
}
