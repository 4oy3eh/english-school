//! Integration tests of the integrity events (step 3.4a): the runner
//! page's events kept once each, append-only, for the student's own
//! attempt only, and listed for the teacher in the page's order. What an
//! event of each kind may carry is unit-tested in
//! `src/integrity/events_tests.rs`.

mod assignment_fixture;
mod common;
mod exam_fixture;

use assignment_fixture::{at, create, join, open_test, published_exam};
use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::App;
use serde_json::{Value, json};
use server::db;

/// A started test: the teacher's and the student's cookies, the test, the
/// attempt and the id of one of its items.
struct Started {
    teacher: String,
    student: String,
    test_id: i64,
    attempt: i64,
    item: i64,
}

/// The made-up exam given to `student`, started by them.
async fn start(app: &App) -> Result<Started, db::Error> {
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(app, &teacher).await?;
    let mut body = open_test(app, exam_id, &[app.student_id]).await?;
    body["closes_at"] = json!(at(app, "3 hours").await?);
    let test_id = create(app, &teacher, body).await?;
    let student = app.login("student").await?;
    let (status, attempt) = join(app, &student, test_id).await?;
    assert_eq!(status, StatusCode::CREATED);
    let attempt = attempt.as_i64().ok_or("no attempt id")?;
    let uri = format!("/api/my/attempts/{attempt}");
    let (_, view, _) = app.call("GET", &uri, Some(&student), None).await?;
    let item = view["sections"][0]["items"][0]["id"]
        .as_i64()
        .ok_or("no item")?;
    Ok(Started {
        teacher,
        student,
        test_id,
        attempt,
        item,
    })
}

/// Posts `batch` to attempt `attempt` as `cookie`; the status.
async fn post(
    app: &App,
    cookie: &str,
    attempt: i64,
    batch: &Value,
) -> Result<StatusCode, db::Error> {
    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/my/attempts/{attempt}/events"))
        .header(header::COOKIE, cookie)
        .header(header::USER_AGENT, "Mozilla/5.0 (test runner)")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(batch.to_string()))?;
    Ok(app.send(request).await?.status())
}

/// The events the teacher reads for the student; the status and the list.
async fn events(app: &App, started: &Started) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!(
        "/api/assignments/{}/students/{}/events",
        started.test_id, app.student_id
    );
    let (status, body, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    Ok((status, body))
}

/// A page load, a leave and a return, and an answer on page `page`.
fn a_page(page: &str, item: i64) -> Value {
    json!({
        "page": page,
        "events": [
            { "seq": 0, "kind": "page_load", "page_ms": 40, "device": "device-0001" },
            { "seq": 1, "kind": "hidden", "page_ms": 5000 },
            { "seq": 2, "kind": "visible", "page_ms": 9000 },
            { "seq": 3, "kind": "answer", "page_ms": 9800, "item_id": item },
        ],
    })
}

/// The `field` of every event in `list`.
fn column(list: &Value, field: &str) -> Vec<Value> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|event| event[field].clone())
        .collect()
}

#[tokio::test]
async fn events_sent_twice_are_kept_once_in_the_page_order() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let (_, none) = events(&app, &started).await?;
    assert_eq!(none, json!([]));
    let first = a_page("page-first", started.item);
    assert_eq!(
        post(&app, &started.student, started.attempt, &first).await?,
        StatusCode::NO_CONTENT
    );
    // A retry of the same batch, and the next page with its own numbers.
    assert_eq!(
        post(&app, &started.student, started.attempt, &first).await?,
        StatusCode::NO_CONTENT
    );
    let second = a_page("page-second", started.item);
    assert_eq!(
        post(&app, &started.student, started.attempt, &second).await?,
        StatusCode::NO_CONTENT
    );
    let (status, list) = events(&app, &started).await?;
    assert_eq!(status, StatusCode::OK);
    let kinds = ["page_load", "hidden", "visible", "answer"].map(Value::from);
    assert_eq!(column(&list, "kind"), [kinds.clone(), kinds].concat());
    let pages = column(&list, "page");
    assert_eq!(pages[0], "page-first");
    assert_eq!(pages[4], "page-second");
    let agents = column(&list, "user_agent");
    assert_eq!(agents[0], "Mozilla/5.0 (test runner)");
    assert_eq!(
        agents[1],
        Value::Null,
        "the User-Agent goes with page loads only"
    );
    assert_eq!(list[3]["item_id"], started.item);
    app.stop().await
}

#[tokio::test]
async fn only_the_student_of_the_attempt_sends_events_of_its_exam() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let batch = a_page("page-first", started.item);
    let other = app.login("other").await?;
    assert_eq!(
        post(&app, &other, started.attempt, &batch).await?,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        post(&app, &started.teacher, started.attempt, &batch).await?,
        StatusCode::FORBIDDEN
    );
    let foreign = a_page("page-first", started.item + 100_000);
    assert_eq!(
        post(&app, &started.student, started.attempt, &foreign).await?,
        StatusCode::NOT_FOUND
    );
    let broken =
        json!({ "page": "page-first", "events": [{ "seq": 0, "kind": "answer", "page_ms": 5 }] });
    assert_eq!(
        post(&app, &started.student, started.attempt, &broken).await?,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (_, list) = events(&app, &started).await?;
    assert_eq!(list, json!([]));
    // Another student's view of the teacher's route.
    let uri = format!(
        "/api/assignments/{}/students/{}/events",
        started.test_id, app.student_id
    );
    let (status, _, _) = app.call("GET", &uri, Some(&started.student), None).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn events_come_after_a_submit_and_stay_unchanged() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let uri = format!("/api/my/attempts/{}/submit", started.attempt);
    let (status, _, _) = app.call("POST", &uri, Some(&started.student), None).await?;
    assert_eq!(status, StatusCode::OK);
    // What the page could not send before the hand-in comes after it.
    let batch = a_page("page-first", started.item);
    assert_eq!(
        post(&app, &started.student, started.attempt, &batch).await?,
        StatusCode::NO_CONTENT
    );
    let pool = app.database.pool();
    let update = sqlx::query("UPDATE integrity_events SET page_ms = 0")
        .execute(pool)
        .await;
    assert!(update.is_err(), "an event is never changed");
    let delete = sqlx::query("DELETE FROM integrity_events")
        .execute(pool)
        .await;
    assert!(delete.is_err(), "an event is never removed");
    let (_, list) = events(&app, &started).await?;
    assert_eq!(column(&list, "page_ms").len(), 4);
    app.stop().await
}

#[tokio::test]
async fn an_attempt_full_of_events_takes_no_more() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    sqlx::query(
        "INSERT INTO integrity_events (attempt_id, page, seq, kind, page_ms, received_at)
         SELECT $1, 'page-filled', n, 'blur', n, now() FROM generate_series(0, 19998) AS n",
    )
    .bind(started.attempt)
    .execute(app.database.pool())
    .await?;
    let batch = a_page("page-first", started.item);
    assert_eq!(
        post(&app, &started.student, started.attempt, &batch).await?,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    app.stop().await
}
