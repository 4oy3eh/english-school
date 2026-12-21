//! Integration tests of tests (assignments): a teacher gives a published
//! exam to students in a window of time, a student joins it, and what a
//! test with a joined student keeps. The made-up exam of `exam_fixture` is
//! an A2 Key: Reading & Writing (60 minutes) and Listening (35).

mod common;
mod exam_fixture;

use axum::http::StatusCode;
use common::App;
use serde_json::{Value, json};
use server::db;

/// The made-up exam, imported and published; its id.
async fn published_exam(app: &App, teacher: &str) -> Result<i64, db::Error> {
    let exam_id = exam_fixture::import(app).await?;
    let publish = format!("/api/exams/{exam_id}/publish");
    let (status, _, _) = app.call("POST", &publish, Some(teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    Ok(exam_id)
}

/// The database's time moved by `interval` (such as `-1 hour`), RFC 3339.
async fn at(app: &App, interval: &str) -> Result<String, db::Error> {
    Ok(sqlx::query_scalar(
        r#"SELECT to_char((now() + $1::interval) AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')"#,
    )
    .bind(interval)
    .fetch_one(app.database.pool())
    .await?)
}

/// A test of `exam_id` open from an hour ago for two hours, both papers,
/// for `students` without extra minutes.
async fn open_test(app: &App, exam_id: i64, students: &[i64]) -> Result<Value, db::Error> {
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

/// The id of user `username`.
async fn user_id(app: &App, username: &str) -> Result<i64, db::Error> {
    Ok(
        sqlx::query_scalar("SELECT id FROM users WHERE username = $1")
            .bind(username)
            .fetch_one(app.database.pool())
            .await?,
    )
}

/// Creates a test; its id.
async fn create(app: &App, teacher: &str, body: Value) -> Result<i64, db::Error> {
    let (status, created, _) = app
        .call("POST", "/api/assignments", Some(teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    created["id"].as_i64().ok_or_else(|| "no id".into())
}

/// Joins test `id` as the student with cookie `student`; the status and
/// the attempt id.
async fn join(app: &App, student: &str, id: i64) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!("/api/my/assignments/{id}/join");
    let (status, body, _) = app.call("POST", &uri, Some(student), None).await?;
    Ok((status, body["attempt_id"].clone()))
}

#[tokio::test]
async fn a_teacher_gives_a_published_exam_to_students() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;

    let (status, options, _) = app
        .call("GET", "/api/assignments/exams", Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(options[0]["id"], exam_id);
    assert_eq!(
        options[0]["papers"],
        json!([{ "paper": "reading_writing", "minutes": 60 }, { "paper": "listening", "minutes": 35 }])
    );

    let mut body = open_test(&app, exam_id, &[app.student_id]).await?;
    body["title"] = json!("  A2 Key for group 1 ");
    body["papers"] = json!(["listening"]);
    body["students"] = json!([{ "student_id": app.student_id, "extra_minutes": 15 }]);
    let id = create(&app, &teacher, body).await?;

    let (status, listed, _) = app
        .call("GET", "/api/assignments", Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    let test = &listed[0];
    assert_eq!(test["id"], id);
    assert_eq!(test["title"], "A2 Key for group 1");
    assert_eq!(test["exam_title"], "Made-up A2 test");
    assert_eq!(test["exam_published"], true);
    assert_eq!(test["papers"], json!(["listening"]));
    assert_eq!(
        (test["minutes"].clone(), test["exam_minutes"].clone()),
        (Value::Null, json!(35))
    );
    assert_eq!(
        test["students"],
        json!([{ "student_id": app.student_id, "extra_minutes": 15, "joined": false }])
    );
    app.stop().await
}

/// Fields of the test `valid` of exam `exam_id`, each with a wrong value.
fn wrong_fields(app: &App, valid: &Value, exam_id: i64) -> [(&'static str, Value); 10] {
    let teacher_id = app.teacher_id;
    let student = app.student_id;
    [
        ("title", json!("  ")),
        ("exam_id", json!(exam_id + 100)),
        ("papers", json!([])),
        ("papers", json!(["writing"])),
        ("minutes", json!(0)),
        ("minutes", json!(601)),
        ("closes_at", valid["opens_at"].clone()),
        ("opens_at", json!("not a time")),
        (
            "students",
            json!([{ "student_id": teacher_id, "extra_minutes": 0 }]),
        ),
        (
            "students",
            json!([{ "student_id": student, "extra_minutes": 0 },
                   { "student_id": student, "extra_minutes": 5 }]),
        ),
    ]
}

#[tokio::test]
async fn a_wrong_test_is_refused_whole() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let valid = open_test(&app, exam_id, &[app.student_id]).await?;
    for (field, value) in wrong_fields(&app, &valid, exam_id) {
        let mut body = valid.clone();
        body[field] = value;
        let (status, _, _) = app
            .call("POST", "/api/assignments", Some(&teacher), Some(body))
            .await?;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{field}");
    }
    let unpublish = format!("/api/exams/{exam_id}/unpublish");
    app.call("POST", &unpublish, Some(&teacher), None).await?;
    let (status, _, _) = app
        .call(
            "POST",
            "/api/assignments",
            Some(&teacher),
            Some(valid.clone()),
        )
        .await?;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "an unpublished exam"
    );

    let student_cookie = app.login("student").await?;
    let (status, _, _) = app
        .call(
            "POST",
            "/api/assignments",
            Some(&student_cookie),
            Some(valid),
        )
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, listed, _) = app
        .call("GET", "/api/assignments", Some(&teacher), None)
        .await?;
    assert_eq!((status, listed), (StatusCode::OK, json!([])));
    app.stop().await
}

#[tokio::test]
async fn an_assigned_student_joins_once_and_another_is_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let mut body = open_test(&app, exam_id, &[app.student_id]).await?;
    body["students"] = json!([{ "student_id": app.student_id, "extra_minutes": 10 }]);
    let id = create(&app, &teacher, body).await?;
    let student = app.login("student").await?;
    let other = app.login("other").await?;

    let (status, mine, _) = app
        .call("GET", "/api/my/assignments", Some(&student), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mine[0]["standing"], "open");
    assert_eq!(mine[0]["minutes"], 60 + 35 + 10);

    let (status, attempt) = join(&app, &student, id).await?;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(join(&app, &student, id).await?, (StatusCode::OK, attempt));
    let (_, mine, _) = app
        .call("GET", "/api/my/assignments", Some(&student), None)
        .await?;
    assert_eq!(mine[0]["standing"], "joined");

    assert_eq!(join(&app, &other, id).await?.0, StatusCode::NOT_FOUND);
    assert_eq!(join(&app, &other, id + 100).await?.0, StatusCode::NOT_FOUND);
    let (_, others, _) = app
        .call("GET", "/api/my/assignments", Some(&other), None)
        .await?;
    assert_eq!(others, json!([]));
    assert_eq!(join(&app, &teacher, id).await?.0, StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn a_student_joins_only_inside_the_window_of_a_published_exam() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let student = app.login("student").await?;
    let other_id = user_id(&app, "other").await?;

    let mut later = open_test(&app, exam_id, &[app.student_id]).await?;
    later["opens_at"] = json!(at(&app, "1 hour").await?);
    later["closes_at"] = json!(at(&app, "2 hours").await?);
    let later = create(&app, &teacher, later).await?;
    let mut closed = open_test(&app, exam_id, &[app.student_id]).await?;
    closed["closes_at"] = json!(at(&app, "-1 minute").await?);
    let closed = create(&app, &teacher, closed).await?;

    let (_, mine, _) = app
        .call("GET", "/api/my/assignments", Some(&student), None)
        .await?;
    assert_eq!(
        mine.as_array().map(Vec::len),
        Some(1),
        "a closed test is not listed"
    );
    assert_eq!(
        (mine[0]["id"].clone(), mine[0]["standing"].clone()),
        (json!(later), json!("upcoming"))
    );
    assert_eq!(join(&app, &student, later).await?.0, StatusCode::CONFLICT);
    assert_eq!(join(&app, &student, closed).await?.0, StatusCode::CONFLICT);

    let open = create(
        &app,
        &teacher,
        open_test(&app, exam_id, &[app.student_id, other_id]).await?,
    )
    .await?;
    let unpublish = format!("/api/exams/{exam_id}/unpublish");
    app.call("POST", &unpublish, Some(&teacher), None).await?;
    assert_eq!(join(&app, &student, open).await?.0, StatusCode::CONFLICT);
    let (_, mine, _) = app
        .call("GET", "/api/my/assignments", Some(&student), None)
        .await?;
    assert_eq!(
        mine,
        json!([]),
        "a test of an unpublished exam is not listed"
    );
    app.stop().await
}

#[tokio::test]
async fn a_test_someone_joined_keeps_its_exam_papers_and_student() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let other_id = user_id(&app, "other").await?;
    let body = open_test(&app, exam_id, &[app.student_id, other_id]).await?;
    let id = create(&app, &teacher, body.clone()).await?;
    let student = app.login("student").await?;
    assert_eq!(join(&app, &student, id).await?.0, StatusCode::CREATED);
    let uri = format!("/api/assignments/{id}");

    let mut fewer_papers = body.clone();
    fewer_papers["papers"] = json!(["listening"]);
    let mut without_student = body.clone();
    without_student["students"] = json!([{ "student_id": other_id, "extra_minutes": 0 }]);
    for changed in [fewer_papers, without_student] {
        let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(changed)).await?;
        assert_eq!(status, StatusCode::CONFLICT);
    }
    let (status, _, _) = app.call("DELETE", &uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    let exam = format!("/api/exams/{exam_id}");
    let (status, _, _) = app.call("DELETE", &exam, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::CONFLICT, "an exam a test uses stays");

    let mut later = body;
    later["title"] = json!("A2 Key, moved");
    later["minutes"] = json!(80);
    later["closes_at"] = json!(at(&app, "3 hours").await?);
    later["students"] = json!([{ "student_id": app.student_id, "extra_minutes": 20 }]);
    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(later)).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, listed, _) = app
        .call("GET", "/api/assignments", Some(&teacher), None)
        .await?;
    assert_eq!(listed[0]["minutes"], 80);
    assert_eq!(
        listed[0]["students"],
        json!([{ "student_id": app.student_id, "extra_minutes": 20, "joined": true }])
    );
    app.stop().await
}

#[tokio::test]
async fn a_test_nobody_joined_changes_and_is_deleted() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let other_id = user_id(&app, "other").await?;
    let body = open_test(&app, exam_id, &[app.student_id]).await?;
    let id = create(&app, &teacher, body.clone()).await?;
    let uri = format!("/api/assignments/{id}");

    let mut changed = body.clone();
    changed["papers"] = json!(["reading_writing"]);
    changed["students"] = json!([{ "student_id": other_id, "extra_minutes": 0 }]);
    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(changed)).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = app
        .call("PUT", "/api/assignments/0", Some(&teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, _) = app.call("DELETE", &uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = app.call("DELETE", &uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let exam = format!("/api/exams/{exam_id}");
    let (status, _, _) = app.call("DELETE", &exam, Some(&teacher), None).await?;
    assert_eq!(
        status,
        StatusCode::NO_CONTENT,
        "no test uses the exam any more"
    );
    app.stop().await
}
