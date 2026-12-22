//! An attempt as the tests of grading and of results set it up: the
//! made-up exam's test started by the student, answers saved by prompt.

use axum::http::StatusCode;
use serde_json::{Value, json};
use server::db;

use crate::{
    assignment_fixture::{at, create, join, open_test, published_exam},
    common::App,
};

/// A started test: the cookies, the test, the attempt and its exam.
pub struct Started {
    /// The teacher's cookie.
    pub teacher: String,
    /// The student's cookie.
    pub student: String,
    /// The test.
    pub test_id: i64,
    /// The student's attempt.
    pub attempt: i64,
    /// The attempt as the student got it: its sections and items.
    pub view: Value,
}

/// The made-up exam's test (both papers, 95 minutes, closing in 3 hours),
/// started by the student.
#[allow(
    dead_code,
    reason = "the tests of two students at one test start their own"
)]
pub async fn start(app: &App) -> Result<Started, db::Error> {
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
    Ok(Started {
        teacher,
        student,
        test_id,
        attempt,
        view,
    })
}

/// The id of the item asking `prompt`.
pub fn item_id(started: &Started, prompt: &str) -> Result<i64, db::Error> {
    let sections = started.view["sections"].as_array().ok_or("no sections")?;
    sections
        .iter()
        .flat_map(|section| section["items"].as_array().into_iter().flatten())
        .find(|item| item["item"]["prompt"] == prompt)
        .and_then(|item| item["id"].as_i64())
        .ok_or_else(|| format!("no item {prompt}").into())
}

/// Sends `body` with `method` to the attempt's `path` as the student; the
/// status.
pub async fn send(
    app: &App,
    started: &Started,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<StatusCode, db::Error> {
    let uri = format!("/api/my/attempts/{}/{path}", started.attempt);
    let (status, _, _) = app.call(method, &uri, Some(&started.student), body).await?;
    Ok(status)
}

/// Saves `answer` to the item asking `prompt` with `revision`.
pub async fn save(
    app: &App,
    started: &Started,
    prompt: &str,
    answer: &str,
    revision: i32,
) -> Result<(), db::Error> {
    let path = format!("answers/{}", item_id(started, prompt)?);
    let body = json!({ "answer": answer, "revision": revision });
    let status = send(app, started, "PUT", &path, Some(body)).await?;
    assert_eq!(status, StatusCode::OK, "{prompt}");
    Ok(())
}

/// The teacher gives the student 10 minutes after the time stopped, and
/// the student starts again.
#[allow(dead_code, reason = "not every test binary reopens an attempt")]
pub async fn reopen(app: &App, started: &Started) -> Result<(), db::Error> {
    let uri = format!(
        "/api/assignments/{}/students/{}/time",
        started.test_id, app.student_id
    );
    let body = json!({ "minutes": 10 });
    let (status, _, _) = app
        .call("POST", &uri, Some(&started.teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        send(app, started, "POST", "resume", None).await?,
        StatusCode::OK
    );
    Ok(())
}
