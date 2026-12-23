//! Integration tests of login: each test gets a database of its own
//! ([`test_database`]), creates a teacher and talks to the router as a
//! browser would, carrying the session cookie by hand.

mod test_database;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    response::Response,
};
use server::{
    AppState,
    auth::{self, CreateUserError, Role},
    db,
    flashcards::Config,
    router,
};
use test_database::TestDatabase;
use tower::ServiceExt;

const USERNAME: &str = "Anna";
const PASSWORD: &str = "correct horse battery";

/// A migrated database of its own with one teacher, and the router over it.
async fn app_with_teacher() -> Result<(TestDatabase, Router), db::Error> {
    let database = TestDatabase::migrated().await?;
    auth::create_user(
        database.pool(),
        USERNAME,
        PASSWORD.to_owned(),
        Role::Teacher,
    )
    .await?;
    let app = router(AppState::new(
        database.pool().clone(),
        Config::default(),
        std::path::PathBuf::new(),
    )?);
    Ok((database, app))
}

/// Sends `POST /api/login` with a JSON body.
async fn login(app: &Router, username: &str, password: &str) -> Result<Response, db::Error> {
    let body = format!(r#"{{"username":"{username}","password":"{password}"}}"#);
    let request = Request::post("/api/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body))?;
    Ok(app.clone().oneshot(request).await?)
}

/// Sends a request without a body, with the session cookie if there is one.
async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
) -> Result<Response, db::Error> {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    Ok(app.clone().oneshot(request.body(Body::empty())?).await?)
}

/// The `name=value` part of the session cookie the response sets.
fn session_cookie(response: &Response) -> Option<String> {
    let set_cookie = response.headers().get(header::SET_COOKIE)?.to_str().ok()?;
    set_cookie.split(';').next().map(str::to_owned)
}

#[tokio::test]
async fn login_starts_a_session_that_me_reads() -> Result<(), db::Error> {
    let (database, app) = app_with_teacher().await?;

    // The username is matched without regard to case.
    let response = login(&app, "anna", PASSWORD).await?;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let set_cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .ok_or("no session cookie")?
        .to_str()?;
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    assert!(set_cookie.contains("SameSite=Lax"), "{set_cookie}");
    let cookie = session_cookie(&response).ok_or("no session cookie")?;

    let response = send(&app, "GET", "/api/me", Some(&cookie)).await?;
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), 1024).await?;
    assert_eq!(&body[..], br#"{"username":"Anna","role":"teacher"}"#);

    database.stop().await
}

#[tokio::test]
async fn wrong_password_and_unknown_user_are_refused() -> Result<(), db::Error> {
    let (database, app) = app_with_teacher().await?;

    let response = login(&app, USERNAME, "wrong password").await?;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(session_cookie(&response), None);

    let response = login(&app, "nobody", PASSWORD).await?;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    database.stop().await
}

#[tokio::test]
async fn me_without_a_session_is_unauthorized() -> Result<(), db::Error> {
    let (database, app) = app_with_teacher().await?;

    let response = send(&app, "GET", "/api/me", None).await?;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    database.stop().await
}

#[tokio::test]
async fn logout_ends_the_session() -> Result<(), db::Error> {
    let (database, app) = app_with_teacher().await?;
    let response = login(&app, USERNAME, PASSWORD).await?;
    let cookie = session_cookie(&response).ok_or("no session cookie")?;

    let response = send(&app, "POST", "/api/logout", Some(&cookie)).await?;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    // The old cookie no longer opens a session.
    let response = send(&app, "GET", "/api/me", Some(&cookie)).await?;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    database.stop().await
}

#[tokio::test]
async fn create_user_refuses_a_taken_username_and_a_short_password() -> Result<(), db::Error> {
    let (database, _app) = app_with_teacher().await?;
    let pool = database.pool();

    let taken = auth::create_user(pool, "ANNA", PASSWORD.to_owned(), Role::Student).await;
    assert!(
        matches!(taken, Err(CreateUserError::UsernameTaken)),
        "{taken:?}"
    );
    let short = auth::create_user(pool, "Boris", "1234567".to_owned(), Role::Student).await;
    assert!(
        matches!(short, Err(CreateUserError::PasswordTooShort)),
        "{short:?}"
    );

    database.stop().await
}
