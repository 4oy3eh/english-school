//! Tests (assignments) as the tests of tests and of attempts set them up:
//! the made-up exam published, a test of it open now, students joining.

use axum::http::StatusCode;
use serde_json::{Value, json};
use server::db;

use crate::{common::App, exam_fixture};

/// The made-up exam, imported and published; its id.
pub async fn published_exam(app: &App, teacher: &str) -> Result<i64, db::Error> {
    let exam_id = exam_fixture::import(app).await?;
    let publish = format!("/api/exams/{exam_id}/publish");
    let (status, _, _) = app.call("POST", &publish, Some(teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    Ok(exam_id)
}

/// The database's time moved by `interval` (such as `-1 hour`), RFC 3339.
pub async fn at(app: &App, interval: &str) -> Result<String, db::Error> {
    Ok(sqlx::query_scalar(
        r#"SELECT to_char((now() + $1::interval) AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')"#,
    )
    .bind(interval)
    .fetch_one(app.database.pool())
    .await?)
}

/// A test of `exam_id` open from an hour ago for two hours, both papers,
/// for `students` without extra minutes.
pub async fn open_test(app: &App, exam_id: i64, students: &[i64]) -> Result<Value, db::Error> {
    let students: Vec<Value> = (students.iter())
        .map(|id| json!({ "student_id": id, "extra_minutes": 0 }))
        .collect();
    Ok(json!({
        "title": "A2 Key for group 1", "exam_id": exam_id,
        "papers": ["listening", "reading_writing"], "minutes": null,
        "opens_at": at(app, "-1 hour").await?, "closes_at": at(app, "1 hour").await?,
        "students": students,
    }))
}

/// Creates a test; its id.
pub async fn create(app: &App, teacher: &str, body: Value) -> Result<i64, db::Error> {
    let (status, created, _) = app
        .call("POST", "/api/assignments", Some(teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    created["id"].as_i64().ok_or_else(|| "no id".into())
}

/// Joins test `id` as the student with cookie `student`; the status and
/// the attempt id.
pub async fn join(app: &App, student: &str, id: i64) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!("/api/my/assignments/{id}/join");
    let (status, body, _) = app.call("POST", &uri, Some(student), None).await?;
    Ok((status, body["attempt_id"].clone()))
}
