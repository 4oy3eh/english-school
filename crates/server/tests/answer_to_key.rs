//! Integration tests of "Add this answer to the key" (step 3.3c2): the
//! answer goes into the exam's published key, counts for every student of
//! the test who gave it, and nothing changes when it is refused.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;

use assignment_fixture::{create, join, open_test, published_exam};
use attempt_fixture::{Started, item_id, save, send};
use axum::http::StatusCode;
use common::App;
use serde_json::{Value, json};
use server::db;

/// The gap the students answer "Tues" to; the key has "Tuesday".
const GAP: &str = "The shop opens on ___.";

/// The made-up exam's test for "student" and "other", both started; the
/// exam's id.
async fn start_both(app: &App) -> Result<(Started, Started, i64), db::Error> {
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(app, &teacher).await?;
    let other_id = other_id(app).await?;
    let body = open_test(app, exam_id, &[app.student_id, other_id]).await?;
    let test_id = create(app, &teacher, body).await?;
    let mut started = Vec::new();
    for username in ["student", "other"] {
        let student = app.login(username).await?;
        let (status, attempt) = join(app, &student, test_id).await?;
        assert_eq!(status, StatusCode::CREATED);
        let attempt = attempt.as_i64().ok_or("no attempt id")?;
        let uri = format!("/api/my/attempts/{attempt}");
        let (_, view, _) = app.call("GET", &uri, Some(&student), None).await?;
        started.push(Started {
            teacher: teacher.clone(),
            student,
            test_id,
            attempt,
            view,
        });
    }
    let other = started.pop().ok_or("no other")?;
    let student = started.pop().ok_or("no student")?;
    Ok((student, other, exam_id))
}

/// Saves `answer` to the gap and submits.
async fn answer_and_submit(app: &App, started: &Started, answer: &str) -> Result<(), db::Error> {
    save(app, started, GAP, answer, 1).await?;
    assert_eq!(
        send(app, started, "POST", "submit", None).await?,
        StatusCode::OK
    );
    Ok(())
}

/// "Add this answer to the key" for the item asking `prompt` in the work of
/// student `student_id`; the status and the body.
async fn add_to_key(
    app: &App,
    started: &Started,
    student_id: i64,
    prompt: &str,
) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!(
        "/api/assignments/{}/students/{student_id}/marks/{}/key",
        started.test_id,
        item_id(started, prompt)?
    );
    let (status, body, _) = app.call("POST", &uri, Some(&started.teacher), None).await?;
    Ok((status, body))
}

/// The awarded marks and whether the teacher set them, of item `id` in the
/// work of `student_id`.
async fn mark(
    app: &App,
    started: &Started,
    student_id: i64,
    id: i64,
) -> Result<(Value, Value), db::Error> {
    let uri = format!(
        "/api/assignments/{}/students/{student_id}/work",
        started.test_id
    );
    let (status, work, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    let found = (work["marks"].as_array().into_iter().flatten())
        .find(|mark| mark["item_id"] == id)
        .cloned()
        .unwrap_or(Value::Null);
    Ok((found["awarded"].clone(), found["by_teacher"].clone()))
}

/// The exam's versions, oldest first: state and the right answers of the
/// gap.
async fn versions(app: &App, exam_id: i64) -> Result<Vec<(String, Value)>, db::Error> {
    let rows: Vec<(String, Value)> = sqlx::query_as(
        "SELECT v.state, i.content -> 'accepted' FROM exam_versions v
         JOIN exam_sections s ON s.version_id = v.id
         JOIN exam_items i ON i.section_id = s.id
         WHERE v.exam_id = $1 AND i.content ->> 'prompt' = $2 ORDER BY v.number",
    )
    .bind(exam_id)
    .bind(GAP)
    .fetch_all(app.database.pool())
    .await?;
    Ok(rows)
}

/// The other student's id.
async fn other_id(app: &App) -> Result<i64, db::Error> {
    Ok(
        sqlx::query_scalar("SELECT id FROM users WHERE username = 'other'")
            .fetch_one(app.database.pool())
            .await?,
    )
}

#[tokio::test]
async fn the_answer_is_published_and_counts_for_everyone_who_gave_it() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (student, other, exam_id) = start_both(&app).await?;
    answer_and_submit(&app, &student, "Tues").await?;
    answer_and_submit(&app, &other, " tues ").await?;
    let gap = item_id(&student, GAP)?;
    let other_id = other_id(&app).await?;
    assert_eq!(mark(&app, &other, other_id, gap).await?.0, json!(0.0));

    let (status, added) = add_to_key(&app, &student, app.student_id, GAP).await?;
    assert_eq!(status, StatusCode::OK, "{added}");
    assert_eq!(added["others"], 1);
    let (awarded, by_teacher) = mark(&app, &student, app.student_id, gap).await?;
    assert_eq!((awarded, by_teacher), (json!(1.0), json!(true)));
    let (awarded, by_teacher) = mark(&app, &other, other_id, gap).await?;
    assert_eq!((awarded, by_teacher), (json!(1.0), json!(true)));
    assert_eq!(
        versions(&app, exam_id).await?,
        vec![
            ("retired".to_owned(), json!(["Tuesday"])),
            ("published".to_owned(), json!(["Tuesday", "Tues"])),
        ]
    );
    let events: Vec<(bool, Option<i64>)> = sqlx::query_as(
        "SELECT correct, replaces FROM answer_events
         WHERE attempt_id = $1 AND exam_item_id = $2 ORDER BY id",
    )
    .bind(student.attempt)
    .bind(gap)
    .fetch_all(app.database.pool())
    .await?;
    assert!(matches!(
        events.as_slice(),
        [(false, None), (true, Some(_))]
    ));

    // Added again: the published key has it, so no new version.
    let (status, _) = add_to_key(&app, &student, app.student_id, GAP).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(versions(&app, exam_id).await?.len(), 2);
    app.stop().await
}

/// The `code` of a refusal.
fn refused(body: &Value) -> String {
    body["code"].as_str().unwrap_or_default().to_owned()
}

/// The draft item asking `prompt` and the section holding it.
fn in_draft(draft: &Value, prompt: &str) -> Result<(i64, i64), db::Error> {
    (draft["sections"].as_array().into_iter().flatten())
        .find_map(|section| {
            let items = section["items"].as_array().into_iter().flatten();
            let item = items
                .into_iter()
                .find(|item| item["item"]["prompt"] == prompt)?;
            Some((item["id"].as_i64()?, section["id"].as_i64()?))
        })
        .ok_or_else(|| format!("no {prompt} in the draft").into())
}

#[tokio::test]
async fn an_answer_is_added_only_to_a_marked_gap() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (student, _, _) = start_both(&app).await?;
    save(&app, &student, "What does the sign say?", "B", 1).await?;
    let (status, _) = add_to_key(&app, &student, app.student_id, GAP).await?;
    assert_eq!(status, StatusCode::CONFLICT, "the student answers");
    answer_and_submit(&app, &student, "Tues").await?;
    let (status, body) =
        add_to_key(&app, &student, app.student_id, "What does the sign say?").await?;
    assert_eq!(
        (status, refused(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "not_applicable".into())
    );
    app.stop().await
}

#[tokio::test]
async fn a_draft_with_problems_or_without_the_gap_changes_nothing() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (student, _, exam_id) = start_both(&app).await?;
    answer_and_submit(&app, &student, "Tues").await?;
    let teacher = Some(student.teacher.as_str());
    let uri = format!("/api/exams/{exam_id}/draft");
    let (code, draft, _) = app.call("POST", &uri, teacher, None).await?;
    assert_eq!(code, StatusCode::OK);
    let (broken, _) = in_draft(&draft, "There is a lot of ___.")?;
    let empty =
        json!({ "item_type": "gap_fill", "prompt": "There is a lot of ___.", "accepted": [] });
    let uri = format!("/api/exams/{exam_id}/draft/items/{broken}");
    let (code, _, _) = app.call("PUT", &uri, teacher, Some(empty)).await?;
    assert_eq!(code, StatusCode::NO_CONTENT);

    let (code, body) = add_to_key(&app, &student, app.student_id, GAP).await?;
    assert_eq!(
        (code, refused(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "draft_problems".into())
    );
    assert!(
        body["problems"]
            .as_array()
            .is_some_and(|list| !list.is_empty())
    );
    let (awarded, _) = mark(&app, &student, app.student_id, item_id(&student, GAP)?).await?;
    assert_eq!(awarded, json!(0.0));
    let kept = versions(&app, exam_id).await?;
    assert_eq!(kept[0], ("published".to_owned(), json!(["Tuesday"])));
    assert_eq!(kept[1], ("draft".to_owned(), json!(["Tuesday"])));

    let (_, section) = in_draft(&draft, GAP)?;
    let uri = format!("/api/exams/{exam_id}/draft/sections/{section}");
    let (code, _, _) = app.call("DELETE", &uri, teacher, None).await?;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let (code, body) = add_to_key(&app, &student, app.student_id, GAP).await?;
    assert_eq!(
        (code, refused(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "not_in_draft".into())
    );
    app.stop().await
}
