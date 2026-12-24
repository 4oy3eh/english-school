//! Integration tests of on-site tests (step 5.1a): everyone sits the test
//! at once, every attempt's time runs from the test's start, the teacher's
//! "Start now", and what an on-site test keeps once a student joined. The
//! made-up exam of `exam_fixture` is an A2 Key: Reading & Writing (60
//! minutes) and Listening (35).

mod assignment_fixture;
mod common;
mod exam_fixture;

use assignment_fixture::{at, create, join, open_test, published_exam};
use axum::http::StatusCode;
use common::App;
use serde_json::{Value, json};
use server::db;

/// The id of the student `other`.
async fn other_id(app: &App) -> Result<i64, db::Error> {
    Ok(
        sqlx::query_scalar("SELECT id FROM users WHERE username = 'other'")
            .fetch_one(app.database.pool())
            .await?,
    )
}

/// An on-site test of 30 minutes starting at `starts_at`, for `students`
/// as `(id, extra minutes)`.
async fn on_site_test(
    app: &App,
    exam_id: i64,
    starts_at: Value,
    students: &[(i64, u16)],
) -> Result<Value, db::Error> {
    let mut body = open_test(app, exam_id, &[]).await?;
    body["kind"] = json!("on_site");
    body["opens_at"] = Value::Null;
    body["closes_at"] = Value::Null;
    body["starts_at"] = starts_at;
    body["minutes"] = json!(30);
    body["students"] = (students.iter())
        .map(|(id, extra)| json!({ "student_id": id, "extra_minutes": extra }))
        .collect();
    Ok(body)
}

/// The only test as the teacher lists it.
async fn listed(app: &App, teacher: &str) -> Result<Value, db::Error> {
    let (status, tests, _) = app
        .call("GET", "/api/assignments", Some(teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    Ok(tests[0].clone())
}

/// The student's tests in "My tests".
async fn mine(app: &App, student: &str) -> Result<Value, db::Error> {
    let (status, tests, _) = app
        .call("GET", "/api/my/assignments", Some(student), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    Ok(tests)
}

/// Starts test `id` now as `user`; the status.
async fn start(app: &App, user: &str, id: i64) -> Result<StatusCode, db::Error> {
    let uri = format!("/api/assignments/{id}/start");
    Ok(app.call("POST", &uri, Some(user), None).await?.0)
}

/// Moves the start of test `id` and of its attempts back by `interval`,
/// as if that much time passed since the start.
async fn age(app: &App, id: i64, interval: &str) -> Result<(), db::Error> {
    let pool = app.database.pool();
    sqlx::query("UPDATE assignments SET starts_at = starts_at - $2::interval WHERE id = $1")
        .bind(id)
        .bind(interval)
        .execute(pool)
        .await?;
    sqlx::query(
        "UPDATE exam_attempts SET started_at = started_at - $2::interval WHERE assignment_id = $1",
    )
    .bind(id)
    .bind(interval)
    .execute(pool)
    .await?;
    Ok(())
}

/// Whether `time` runs with between `minutes - 1` and `minutes` left.
fn runs_with(time: &Value, minutes: i64) -> bool {
    let left = time["remaining_ms"].as_i64().unwrap_or(-1);
    time["state"] == "running" && left > (minutes - 1) * 60_000 && left <= minutes * 60_000
}

#[tokio::test]
async fn an_on_site_test_waits_for_its_start_then_everyone_ends_together() -> Result<(), db::Error>
{
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let student = app.login("student").await?;
    let other = app.login("other").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let students = [(app.student_id, 0), (other_id(&app).await?, 0)];
    let id = create(
        &app,
        &teacher,
        on_site_test(&app, exam_id, Value::Null, &students).await?,
    )
    .await?;

    let test = listed(&app, &teacher).await?;
    assert_eq!(
        (
            &test["kind"],
            &test["starts_at"],
            &test["opens_at"],
            &test["closes_at"]
        ),
        (&json!("on_site"), &Value::Null, &Value::Null, &Value::Null)
    );
    let waiting = mine(&app, &student).await?;
    assert_eq!(
        (&waiting[0]["standing"], &waiting[0]["minutes"]),
        (&json!("upcoming"), &json!(30))
    );
    assert_eq!(join(&app, &student, id).await?.0, StatusCode::CONFLICT);

    assert_eq!(start(&app, &teacher, id).await?, StatusCode::NO_CONTENT);
    assert_eq!(start(&app, &teacher, id).await?, StatusCode::CONFLICT);
    assert!(listed(&app, &teacher).await?["starts_at"].is_string());
    assert_eq!(mine(&app, &student).await?[0]["standing"], "open");
    assert_eq!(join(&app, &student, id).await?.0, StatusCode::CREATED);

    // Twenty minutes later the other student comes: the same end, less time.
    age(&app, id, "20 minutes").await?;
    assert_eq!(join(&app, &other, id).await?.0, StatusCode::CREATED);
    let test = listed(&app, &teacher).await?;
    let (first, late) = (
        &test["students"][0]["attempt"],
        &test["students"][1]["attempt"],
    );
    assert!(
        runs_with(first, 10) && runs_with(late, 10),
        "{first} {late}"
    );
    assert_eq!(first["deadline"], late["deadline"]);
    app.stop().await
}

#[tokio::test]
async fn a_late_student_joins_only_while_their_time_from_the_start_runs() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let student = app.login("student").await?;
    let other = app.login("other").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let started = json!(at(&app, "-2 hours").await?);
    let students = [(app.student_id, 0), (other_id(&app).await?, 100)];
    let id = create(
        &app,
        &teacher,
        on_site_test(&app, exam_id, started, &students).await?,
    )
    .await?;

    assert_eq!(mine(&app, &student).await?, json!([]));
    assert_eq!(join(&app, &student, id).await?.0, StatusCode::CONFLICT);
    assert_eq!(mine(&app, &other).await?[0]["standing"], "open");
    assert_eq!(join(&app, &other, id).await?.0, StatusCode::CREATED);
    let test = listed(&app, &teacher).await?;
    let other_row = (test["students"].as_array().into_iter().flatten())
        .find(|row| row["student_id"] == students[1].0);
    let late = other_row.map_or(Value::Null, |row| row["attempt"].clone());
    assert!(runs_with(&late, 30 + 100 - 120), "{late}");
    app.stop().await
}

#[tokio::test]
async fn an_on_site_test_keeps_its_start_minutes_and_kind_once_joined() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let student = app.login("student").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let planned = json!(at(&app, "1 hour").await?);
    let body = on_site_test(&app, exam_id, planned, &[(app.student_id, 0)]).await?;
    let id = create(&app, &teacher, body.clone()).await?;
    let uri = format!("/api/assignments/{id}");

    // Nobody joined: the start moves, then "Start now" moves it earlier.
    let mut later = body.clone();
    later["starts_at"] = json!(at(&app, "2 hours").await?);
    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(later)).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(start(&app, &teacher, id).await?, StatusCode::NO_CONTENT);
    assert_eq!(join(&app, &student, id).await?.0, StatusCode::CREATED);

    let mut current = body.clone();
    current["starts_at"] = listed(&app, &teacher).await?["starts_at"].clone();
    let mut moved = current.clone();
    moved["starts_at"] = json!(at(&app, "1 minute").await?);
    let mut longer = current.clone();
    longer["minutes"] = json!(45);
    let mut window = open_test(&app, exam_id, &[app.student_id]).await?;
    window["minutes"] = json!(30);
    for changed in [moved, longer, window] {
        let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(changed)).await?;
        assert_eq!(status, StatusCode::CONFLICT);
    }
    current["title"] = json!("A2 Key on Friday");
    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(current)).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    app.stop().await
}

#[tokio::test]
async fn a_window_or_start_that_does_not_fit_the_kind_is_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let student = app.login("student").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let on_site = on_site_test(&app, exam_id, Value::Null, &[(app.student_id, 0)]).await?;
    let window = open_test(&app, exam_id, &[app.student_id]).await?;
    let now = json!(at(&app, "0 minutes").await?);

    let mut with_window = on_site.clone();
    with_window["opens_at"] = window["opens_at"].clone();
    let mut no_close = window.clone();
    no_close["closes_at"] = Value::Null;
    let mut with_start = window.clone();
    with_start["starts_at"] = now;
    let mut bad_start = on_site.clone();
    bad_start["starts_at"] = json!("not a time");
    for body in [with_window, no_close, with_start, bad_start] {
        let (status, _, _) = app
            .call(
                "POST",
                "/api/assignments",
                Some(&teacher),
                Some(body.clone()),
            )
            .await?;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }

    let window_id = create(&app, &teacher, window).await?;
    assert_eq!(listed(&app, &teacher).await?["kind"], "window");
    assert_eq!(
        start(&app, &teacher, window_id).await?,
        StatusCode::CONFLICT
    );
    assert_eq!(
        start(&app, &teacher, window_id + 100).await?,
        StatusCode::NOT_FOUND
    );
    let on_site_id = create(&app, &teacher, on_site).await?;
    assert_eq!(
        start(&app, &student, on_site_id).await?,
        StatusCode::FORBIDDEN
    );
    app.stop().await
}
