//! Integration tests of picking one's name from a test's list (step 5.1i):
//! a student created without a password takes their name with a new one,
//! nobody else can take it, a teacher frees it, and the list is open only
//! inside the test's window.

mod assignment_fixture;
mod common;
mod exam_fixture;

use assignment_fixture::{at, create, join, open_test, published_exam};
use axum::http::StatusCode;
use common::App;
use serde_json::{Value, json};
use server::db;

/// A student without a password, created by the teacher; returns their id.
async fn unclaimed_student(app: &App, teacher: &str, name: &str) -> Result<i64, db::Error> {
    let body = json!({ "username": name });
    let (status, created, _) = app
        .call("POST", "/api/students", Some(teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    created["id"].as_i64().ok_or_else(|| "no id".into())
}

/// Picks `student_id` on test `test_id` with `password`: the status and the
/// session cookie.
async fn claim(
    app: &App,
    test_id: i64,
    student_id: i64,
    password: &str,
) -> Result<(StatusCode, Option<String>), db::Error> {
    let uri = format!("/api/pick/{test_id}/claim");
    let body = json!({ "student_id": student_id, "password": password });
    let (status, _, cookie) = app.call("POST", &uri, None, Some(body)).await?;
    Ok((status, cookie))
}

/// Logs `username` in with `password`: the status.
async fn login(app: &App, username: &str, password: &str) -> Result<StatusCode, db::Error> {
    let body = json!({ "username": username, "password": password });
    Ok(app.call("POST", "/api/login", None, Some(body)).await?.0)
}

#[tokio::test]
async fn a_student_takes_their_name_once_and_logs_in_with_the_password() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let anna = unclaimed_student(&app, &teacher, "Anna Petrova").await?;
    let id = create(&app, &teacher, open_test(&app, exam_id, &[anna]).await?).await?;
    let list = format!("/api/pick/{id}");

    // Without a password the name logs in with nothing.
    assert_eq!(
        login(&app, "Anna Petrova", "").await?,
        StatusCode::UNAUTHORIZED
    );
    let (status, names, _) = app.call("GET", &list, None, None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        names["students"],
        json!([{ "id": anna, "name": "Anna Petrova", "taken": false }])
    );

    assert_eq!(
        claim(&app, id, anna, "short").await?.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, cookie) = claim(&app, id, anna, "anna-secret").await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let cookie = cookie.ok_or("no session cookie")?;
    let (status, _) = join(&app, &cookie, id).await?;
    assert_eq!(status, StatusCode::CREATED);

    // Taken: nobody takes it again, and the list says so.
    assert_eq!(
        claim(&app, id, anna, "another-one").await?.0,
        StatusCode::CONFLICT
    );
    let (_, names, _) = app.call("GET", &list, None, None).await?;
    assert_eq!(names["students"][0]["taken"], true);
    assert_eq!(
        login(&app, "anna petrova", "anna-secret").await?,
        StatusCode::NO_CONTENT
    );
    app.stop().await
}

#[tokio::test]
async fn a_teacher_frees_a_name_taken_by_mistake() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let anna = unclaimed_student(&app, &teacher, "Anna").await?;
    let id = create(&app, &teacher, open_test(&app, exam_id, &[anna]).await?).await?;
    let (_, cookie) = claim(&app, id, anna, "not-annas").await?;
    let cookie = cookie.ok_or("no session cookie")?;

    let free = format!("/api/students/{anna}/password");
    let (status, _, _) = app.call("DELETE", &free, Some(&cookie), None).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = app.call("DELETE", &free, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // The session of whoever took it ends; the real Anna takes it now.
    let (status, _, _) = app.call("GET", "/api/me", Some(&cookie), None).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (_, students, _) = app
        .call("GET", "/api/students", Some(&teacher), None)
        .await?;
    let listed: Vec<&Value> = (students.as_array().ok_or("no list")?.iter())
        .filter(|student| student["id"] == anna)
        .collect();
    assert_eq!(listed[0]["has_password"], false);
    assert_eq!(
        claim(&app, id, anna, "annas-own").await?.0,
        StatusCode::NO_CONTENT
    );
    let (status, _, _) = app
        .call(
            "DELETE",
            "/api/students/999999/password",
            Some(&teacher),
            None,
        )
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn the_list_is_open_only_inside_the_window_and_to_its_students() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let anna = unclaimed_student(&app, &teacher, "Anna").await?;
    let boris = unclaimed_student(&app, &teacher, "Boris").await?;
    let open = create(&app, &teacher, open_test(&app, exam_id, &[anna]).await?).await?;
    let mut later = open_test(&app, exam_id, &[anna]).await?;
    later["opens_at"] = json!(at(&app, "1 day").await?);
    later["closes_at"] = json!(at(&app, "2 days").await?);
    let later = create(&app, &teacher, later).await?;

    let (status, _, _) = app
        .call("GET", &format!("/api/pick/{later}"), None, None)
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        claim(&app, later, anna, "anna-secret").await?.0,
        StatusCode::NOT_FOUND
    );
    // Boris is not on the test: his name is not taken through it.
    assert_eq!(
        claim(&app, open, boris, "boris-secret").await?.0,
        StatusCode::NOT_FOUND
    );
    // A teacher's account is never on a list.
    assert_eq!(
        claim(&app, open, app.teacher_id, "teacher-new").await?.0,
        StatusCode::NOT_FOUND
    );
    app.stop().await
}
