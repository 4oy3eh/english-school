//! Integration tests of flashcards: a teacher makes a deck and a card, a
//! student reviews it, and the roles are kept apart. Each test starts a
//! throwaway embedded Postgres and talks to the router as a browser would.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use server::{
    AppState,
    auth::{self, Role},
    db,
    flashcards::Config,
    router,
};
use tower::ServiceExt;

const PASSWORD: &str = "correct horse battery";

/// A migrated throwaway database with a teacher and two students.
struct App {
    database: db::Database,
    router: Router,
    teacher_id: i64,
    student_id: i64,
}

impl App {
    async fn start() -> Result<Self, db::Error> {
        let database = db::Database::temporary().await?;
        db::migrate(database.pool()).await?;
        let pool = database.pool();
        let teacher_id =
            auth::create_user(pool, "teacher", PASSWORD.to_owned(), Role::Teacher).await?;
        let student_id =
            auth::create_user(pool, "student", PASSWORD.to_owned(), Role::Student).await?;
        auth::create_user(pool, "other", PASSWORD.to_owned(), Role::Student).await?;
        let router = router(AppState::new(pool.clone(), Config::default())?);
        Ok(Self {
            database,
            router,
            teacher_id,
            student_id,
        })
    }

    /// Logs `username` in and returns the session cookie.
    async fn login(&self, username: &str) -> Result<String, db::Error> {
        let body = json!({ "username": username, "password": PASSWORD });
        let (status, _, cookie) = self.call("POST", "/api/login", None, Some(body)).await?;
        assert_eq!(status, StatusCode::NO_CONTENT);
        cookie.ok_or_else(|| "no session cookie".into())
    }

    /// Sends a request with an optional cookie and JSON body; returns the
    /// status, the JSON body (`Null` when empty) and a new session cookie.
    async fn call(
        &self,
        method: &str,
        uri: &str,
        cookie: Option<&str>,
        body: Option<Value>,
    ) -> Result<(StatusCode, Value, Option<String>), db::Error> {
        let mut request = Request::builder().method(method).uri(uri);
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let request = match body {
            Some(body) => request
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))?,
            None => request.body(Body::empty())?,
        };
        let response = self.router.clone().oneshot(request).await?;
        let status = response.status();
        let cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .map(str::to_owned);
        let bytes = to_bytes(response.into_body(), 1 << 20).await?;
        let json = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)?
        };
        Ok((status, json, cookie))
    }

    /// As the teacher: a deck given to the first student, with one card.
    /// Returns the deck id and the card id.
    async fn deck_with_card(&self, teacher: &str) -> Result<(i64, i64), db::Error> {
        let deck = json!({ "title": "Food", "student_ids": [self.student_id] });
        let (status, body, _) = self
            .call("POST", "/api/decks", Some(teacher), Some(deck))
            .await?;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let deck_id = body["id"].as_i64().ok_or("no deck id")?;
        let card = json!({ "front": "apple", "back": " Яблоко " });
        let uri = format!("/api/decks/{deck_id}/cards");
        let (status, body, _) = self.call("POST", &uri, Some(teacher), Some(card)).await?;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        Ok((deck_id, body["id"].as_i64().ok_or("no card id")?))
    }
}

/// A review body: the typed answer, 1.5 s to the first correct letter.
fn review(answer: &str) -> Value {
    json!({ "answer": answer, "response_ms": 1500, "total_ms": 2500 })
}

#[tokio::test]
async fn a_student_reviews_a_card_the_teacher_made() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (deck_id, card_id) = app.deck_with_card(&teacher).await?;
    let (_, decks, _) = app.call("GET", "/api/decks", Some(&teacher), None).await?;
    assert_eq!(decks[0]["cards"], 1);
    assert_eq!(decks[0]["student_ids"], json!([app.student_id]));

    let student = app.login("student").await?;
    let (status, due, _) = app
        .call("GET", "/api/cards/due", Some(&student), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(due[0]["id"], card_id);
    assert_eq!(due[0]["deck_id"], deck_id);
    assert_eq!(due[0]["back"], "Яблоко");

    // Case and spaces are ignored; the first answer is Good (too few answers
    // for time to count).
    let uri = format!("/api/cards/{card_id}/review");
    let (status, result, _) = app
        .call("POST", &uri, Some(&student), Some(review("яблоко")))
        .await?;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["correct"], true);
    assert_eq!(result["grade"], "good");
    assert!(result["interval_days"].as_f64() >= Some(1.0), "{result}");

    let (_, due, _) = app
        .call("GET", "/api/cards/due", Some(&student), None)
        .await?;
    assert_eq!(due, json!([]));
    let events: Vec<(String, bool, Option<i32>, i32, String)> = sqlx::query_as(
        "SELECT mode, correct, response_ms, total_ms, grade FROM answer_events WHERE card_id = $1",
    )
    .bind(card_id)
    .fetch_all(app.database.pool())
    .await?;
    let expected = (
        "flashcards".to_owned(),
        true,
        Some(1500),
        2500,
        "good".to_owned(),
    );
    assert_eq!(events, [expected]);

    app.database.stop().await
}

#[tokio::test]
async fn a_wrong_answer_is_again_and_comes_back_soon() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (_, card_id) = app.deck_with_card(&teacher).await?;
    let student = app.login("student").await?;

    let uri = format!("/api/cards/{card_id}/review");
    let (_, result, _) = app
        .call("POST", &uri, Some(&student), Some(review("pear")))
        .await?;
    assert_eq!(result["correct"], false);
    assert_eq!(result["grade"], "again");
    assert!(
        result["interval_days"].as_f64() < Some(1.0 / 24.0),
        "{result}"
    );

    app.database.stop().await
}

#[tokio::test]
async fn due_cards_can_be_limited_to_one_deck() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    app.deck_with_card(&teacher).await?;
    let (second_deck, second_card) = app.deck_with_card(&teacher).await?;
    let student = app.login("student").await?;

    let (_, all, _) = app
        .call("GET", "/api/cards/due", Some(&student), None)
        .await?;
    assert_eq!(all.as_array().map(Vec::len), Some(2));
    let uri = format!("/api/cards/due?deck_id={second_deck}");
    let (_, one, _) = app.call("GET", &uri, Some(&student), None).await?;
    assert_eq!(one.as_array().map(Vec::len), Some(1));
    assert_eq!(one[0]["id"], second_card);

    app.database.stop().await
}

#[tokio::test]
async fn each_role_reaches_only_its_own_routes() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (_, card_id) = app.deck_with_card(&teacher).await?;
    let student = app.login("student").await?;
    let other = app.login("other").await?;
    let deck = json!({ "title": "Mine", "student_ids": [] });

    let (status, _, _) = app.call("GET", "/api/cards/due", None, None).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = app
        .call("GET", "/api/cards/due", Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = app
        .call("POST", "/api/decks", Some(&student), Some(deck))
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = app
        .call("GET", "/api/students", Some(&student), None)
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // A card of a deck the student was not given is not found.
    let uri = format!("/api/cards/{card_id}/review");
    let (status, _, _) = app
        .call("POST", &uri, Some(&other), Some(review("яблоко")))
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, due, _) = app
        .call("GET", "/api/cards/due", Some(&other), None)
        .await?;
    assert_eq!(due, json!([]));

    app.database.stop().await
}

#[tokio::test]
async fn a_deck_needs_a_title_and_students_only() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (_, students, _) = app
        .call("GET", "/api/students", Some(&teacher), None)
        .await?;
    assert_eq!(students[0]["username"], "other");
    assert_eq!(students[1]["username"], "student");
    assert_eq!(students.as_array().map(Vec::len), Some(2));

    let empty_title = json!({ "title": "  ", "student_ids": [] });
    let (status, _, _) = app
        .call("POST", "/api/decks", Some(&teacher), Some(empty_title))
        .await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let to_teacher = json!({ "title": "Food", "student_ids": [app.teacher_id] });
    let (status, _, _) = app
        .call("POST", "/api/decks", Some(&teacher), Some(to_teacher))
        .await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, decks, _) = app.call("GET", "/api/decks", Some(&teacher), None).await?;
    assert_eq!(decks, json!([]), "a refused deck is not kept");

    app.database.stop().await
}
