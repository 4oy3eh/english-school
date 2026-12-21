//! Integration tests of the "Students" section: student accounts made by a
//! teacher, new passwords, groups, and the wait after failed logins.

mod common;

use axum::http::{StatusCode, header};
use common::{App, PASSWORD};
use serde_json::{Value, json};
use server::{db, throttle::FREE_FAILURES};

/// Logs in with any password; the status of the answer.
async fn try_login(app: &App, username: &str, password: &str) -> Result<StatusCode, db::Error> {
    let body = json!({ "username": username, "password": password });
    Ok(app.call("POST", "/api/login", None, Some(body)).await?.0)
}

/// The students as the teacher lists them.
async fn students(app: &App, teacher: &str) -> Result<Value, db::Error> {
    let (status, body, _) = app
        .call("GET", "/api/students", Some(teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    Ok(body)
}

/// The groups as the teacher lists them.
async fn groups(app: &App, teacher: &str) -> Result<Value, db::Error> {
    let (status, body, _) = app.call("GET", "/api/groups", Some(teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(body)
}

#[tokio::test]
async fn a_teacher_creates_a_student_who_logs_in() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let new =
        |username: &str, password: &str| json!({ "username": username, "password": password });

    let (status, created, _) = app
        .call(
            "POST",
            "/api/students",
            Some(&teacher),
            Some(new(" Vera ", "vera-secret")),
        )
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        try_login(&app, "vera", "vera-secret").await?,
        StatusCode::NO_CONTENT
    );
    let listed = students(&app, &teacher).await?;
    assert_eq!(listed[2]["id"], created["id"]);
    assert_eq!(listed[2]["username"], "Vera");
    assert_eq!(listed[2]["group_ids"], json!([]));
    assert_eq!(listed[2]["locked"], false);

    for (body, expected) in [
        (new("VERA", "another-secret"), StatusCode::CONFLICT),
        (
            new("  ", "another-secret"),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (new("Gleb", "short"), StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let (status, _, _) = app
            .call("POST", "/api/students", Some(&teacher), Some(body))
            .await?;
        assert_eq!(status, expected);
    }
    let student = app.login("student").await?;
    let (status, _, _) = app
        .call(
            "POST",
            "/api/students",
            Some(&student),
            Some(new("Gleb", "gleb-secret")),
        )
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        students(&app, &teacher).await?.as_array().map(Vec::len),
        Some(3)
    );
    app.stop().await
}

#[tokio::test]
async fn a_new_password_ends_the_students_sessions() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let student = app.login("student").await?;
    let uri = format!("/api/students/{}/password", app.student_id);

    let new_password = format!("new {PASSWORD}");
    let short = json!({ "password": &PASSWORD[..5] });
    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(short)).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let password = json!({ "password": &new_password });
    let (status, _, _) = app
        .call("PUT", &uri, Some(&teacher), Some(password.clone()))
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, _) = app.call("GET", "/api/me", Some(&student), None).await?;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "the old session has ended"
    );
    assert_eq!(
        try_login(&app, "student", PASSWORD).await?,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        try_login(&app, "student", &new_password).await?,
        StatusCode::NO_CONTENT
    );

    // A teacher's password is not changed here.
    let uri = format!("/api/students/{}/password", app.teacher_id);
    let (status, _, _) = app
        .call("PUT", &uri, Some(&teacher), Some(password))
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn groups_are_made_changed_and_deleted() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let group = |name: &str, level: &str, ids: Vec<i64>| json!({ "name": name, "level": level, "student_ids": ids });
    let body = group(" Tuesday B1 ", "B1_PRELIMINARY", vec![app.student_id]);
    let (status, created, _) = app
        .call("POST", "/api/groups", Some(&teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap_or_default();
    let listed = groups(&app, &teacher).await?;
    assert_eq!(listed[0]["name"], "Tuesday B1");
    assert_eq!(listed[0]["level"], "B1_PRELIMINARY");
    assert_eq!(listed[0]["student_ids"], json!([app.student_id]));
    assert_eq!(students(&app, &teacher).await?[1]["group_ids"], json!([id]));

    let uri = format!("/api/groups/{id}");
    let body = group("Tuesday A2", "A2_KEY", vec![]);
    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(body)).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let listed = groups(&app, &teacher).await?;
    assert_eq!(listed[0]["name"], "Tuesday A2");
    assert_eq!(listed[0]["student_ids"], json!([]));

    let (status, _, _) = app.call("DELETE", &uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(groups(&app, &teacher).await?, json!([]));
    assert_eq!(
        students(&app, &teacher).await?.as_array().map(Vec::len),
        Some(2)
    );
    let (status, _, _) = app.call("DELETE", &uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let body = group("Tuesday A2", "A2_KEY", vec![]);
    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(body)).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn a_wrong_group_is_refused_and_nothing_is_written() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let group = |name: &str, level: &str, ids: Vec<i64>| json!({ "name": name, "level": level, "student_ids": ids });
    let body = group("Movers", "A1_MOVERS", vec![]);
    let (status, _, _) = app
        .call("POST", "/api/groups", Some(&teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::CREATED);

    for (body, expected) in [
        (group("MOVERS", "A2_KEY", vec![]), StatusCode::CONFLICT),
        (
            group(" ", "A2_KEY", vec![]),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            group("Reasoning", "IQ", vec![]),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            group("Staff", "A2_KEY", vec![app.teacher_id]),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ] {
        let (status, _, _) = app
            .call("POST", "/api/groups", Some(&teacher), Some(body))
            .await?;
        assert_eq!(status, expected);
    }
    assert_eq!(
        groups(&app, &teacher).await?.as_array().map(Vec::len),
        Some(1)
    );

    let student = app.login("student").await?;
    let (status, _, _) = app.call("GET", "/api/groups", Some(&student), None).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn logins_wait_after_failures_until_a_teacher_lifts_the_wait() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    for _ in 0..FREE_FAILURES {
        assert_eq!(
            try_login(&app, "Student", "wrong").await?,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            try_login(&app, "nobody", "wrong").await?,
            StatusCode::UNAUTHORIZED
        );
    }

    // Even the right password waits; an unknown username waits the same.
    let body = json!({ "username": "student", "password": PASSWORD });
    let request = axum::http::Request::post("/api/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(body.to_string()))?;
    let response = app.send(request).await?;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(response.headers().contains_key(header::RETRY_AFTER));
    assert_eq!(
        try_login(&app, "nobody", "wrong").await?,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        try_login(&app, "other", PASSWORD).await?,
        StatusCode::NO_CONTENT
    );
    assert_eq!(students(&app, &teacher).await?[1]["locked"], true);

    let uri = format!("/api/students/{}/lock", app.student_id);
    let (status, _, _) = app.call("DELETE", &uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(students(&app, &teacher).await?[1]["locked"], false);
    assert_eq!(
        try_login(&app, "student", PASSWORD).await?,
        StatusCode::NO_CONTENT
    );
    let uri = format!("/api/students/{}/lock", app.teacher_id);
    let (status, _, _) = app.call("DELETE", &uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}
