//! Integration tests of flashcards: a teacher makes a deck and a card, a
//! student reviews it, and the roles are kept apart. Each test starts a
//! throwaway embedded Postgres and talks to the router as a browser would.

mod common;

use axum::http::StatusCode;
use common::App;
use serde_json::{Value, json};
use server::{
    auth::{self, Role},
    db,
};

/// As the teacher: a deck given to the first student, with one card.
/// Returns the deck id and the card id.
async fn deck_with_card(app: &App, teacher: &str) -> Result<(i64, i64), db::Error> {
    let deck = json!({ "title": "Food", "student_ids": [app.student_id] });
    let (status, body, _) = app
        .call("POST", "/api/decks", Some(teacher), Some(deck))
        .await?;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let deck_id = body["id"].as_i64().ok_or("no deck id")?;
    let cards = json!({ "cards": [{ "front": "apple", "back": " Яблоко " }] });
    let uri = format!("/api/decks/{deck_id}/cards");
    let (status, body, _) = app.call("POST", &uri, Some(teacher), Some(cards)).await?;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    Ok((deck_id, body["ids"][0].as_i64().ok_or("no card id")?))
}

/// The fronts of a deck's cards as the teacher lists them.
async fn fronts(app: &App, teacher: &str, deck_id: i64) -> Result<Value, db::Error> {
    let uri = format!("/api/decks/{deck_id}/cards");
    let (status, cards, _) = app.call("GET", &uri, Some(teacher), None).await?;
    assert_eq!(status, StatusCode::OK, "{cards}");
    let cards = cards.as_array().ok_or("no card list")?;
    Ok(cards.iter().map(|card| card["front"].clone()).collect())
}

/// A review body: the typed answer, 1.5 s to the first correct letter.
fn review(answer: &str) -> Value {
    json!({ "answer": answer, "response_ms": 1500, "total_ms": 2500 })
}

/// The due card carries its deck's creation time: RFC 3339 in UTC to the
/// second, the same moment as `decks.created_at`.
async fn assert_deck_created_at(app: &App, card: &Value, deck_id: i64) -> Result<(), db::Error> {
    let given = card["deck_created_at"]
        .as_str()
        .ok_or("no deck_created_at")?;
    let (same,): (bool,) = sqlx::query_as(
        "SELECT $1::timestamptz = date_trunc('second', created_at) FROM decks WHERE id = $2",
    )
    .bind(given)
    .bind(deck_id)
    .fetch_one(app.database.pool())
    .await?;
    assert!(same && given.len() == 20 && given.ends_with('Z'), "{given}");
    Ok(())
}

#[tokio::test]
async fn a_student_reviews_a_card_the_teacher_made() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (deck_id, card_id) = deck_with_card(&app, &teacher).await?;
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
    assert_deck_created_at(&app, &due[0], deck_id).await?;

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

    app.stop().await
}

#[tokio::test]
async fn a_wrong_answer_is_again_and_comes_back_soon() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (_, card_id) = deck_with_card(&app, &teacher).await?;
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

    app.stop().await
}

#[tokio::test]
async fn due_cards_can_be_limited_to_one_deck() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    deck_with_card(&app, &teacher).await?;
    let (second_deck, second_card) = deck_with_card(&app, &teacher).await?;
    let student = app.login("student").await?;

    let (_, all, _) = app
        .call("GET", "/api/cards/due", Some(&student), None)
        .await?;
    assert_eq!(all.as_array().map(Vec::len), Some(2));
    let uri = format!("/api/cards/due?deck_id={second_deck}");
    let (_, one, _) = app.call("GET", &uri, Some(&student), None).await?;
    assert_eq!(one.as_array().map(Vec::len), Some(1));
    assert_eq!(one[0]["id"], second_card);

    app.stop().await
}

#[tokio::test]
async fn each_role_reaches_only_its_own_routes() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (_, card_id) = deck_with_card(&app, &teacher).await?;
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

    app.stop().await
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

    app.stop().await
}

#[tokio::test]
async fn a_teacher_adds_many_cards_lists_and_changes_them() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (deck_id, card_id) = deck_with_card(&app, &teacher).await?;
    let uri = format!("/api/decks/{deck_id}/cards");
    let more = json!({ "cards": [
        { "front": "pear", "back": "груша" },
        { "front": "plum", "back": "слива" },
    ] });
    let (status, added, _) = app.call("POST", &uri, Some(&teacher), Some(more)).await?;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    assert_eq!(added["ids"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        fronts(&app, &teacher, deck_id).await?,
        json!(["apple", "pear", "plum"])
    );

    let fixed = json!({ "front": " apple ", "back": "яблочко" });
    let card_uri = format!("{uri}/{card_id}");
    let (status, _, _) = app
        .call("PUT", &card_uri, Some(&teacher), Some(fixed))
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, cards, _) = app.call("GET", &uri, Some(&teacher), None).await?;
    assert_eq!(
        cards[0],
        json!({ "id": card_id, "front": "apple", "back": "яблочко" })
    );
    let (_, decks, _) = app.call("GET", "/api/decks", Some(&teacher), None).await?;
    assert_eq!(decks[0]["cards"], 3);

    app.stop().await
}

#[tokio::test]
async fn cards_with_an_empty_side_are_refused_together() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (deck_id, card_id) = deck_with_card(&app, &teacher).await?;
    let uri = format!("/api/decks/{deck_id}/cards");
    let one_empty = json!({ "cards": [
        { "front": "pear", "back": "груша" },
        { "front": "plum", "back": "  " },
    ] });
    for body in [one_empty, json!({ "cards": [] })] {
        let (status, _, _) = app.call("POST", &uri, Some(&teacher), Some(body)).await?;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let emptied = json!({ "front": "apple", "back": "" });
    let card_uri = format!("{uri}/{card_id}");
    let (status, _, _) = app
        .call("PUT", &card_uri, Some(&teacher), Some(emptied))
        .await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        fronts(&app, &teacher, deck_id).await?,
        json!(["apple"]),
        "nothing written"
    );

    app.stop().await
}

#[tokio::test]
async fn an_answered_card_is_hidden_and_keeps_its_answers() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (deck_id, card_id) = deck_with_card(&app, &teacher).await?;
    let student = app.login("student").await?;
    let review_uri = format!("/api/cards/{card_id}/review");
    app.call("POST", &review_uri, Some(&student), Some(review("яблоко")))
        .await?;

    let card_uri = format!("/api/decks/{deck_id}/cards/{card_id}");
    let (status, _, _) = app.call("DELETE", &card_uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(fronts(&app, &teacher, deck_id).await?, json!([]));
    let (_, decks, _) = app.call("GET", "/api/decks", Some(&teacher), None).await?;
    assert_eq!(decks[0]["cards"], 0);
    let (status, _, _) = app
        .call("POST", &review_uri, Some(&student), Some(review("яблоко")))
        .await?;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a hidden card is not reviewed"
    );
    let (status, _, _) = app.call("DELETE", &card_uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND, "removed once");

    let (events, hidden): (i64, bool) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM answer_events WHERE card_id = $1),
                (SELECT hidden_at IS NOT NULL FROM cards WHERE id = $1)",
    )
    .bind(card_id)
    .fetch_one(app.database.pool())
    .await?;
    assert_eq!((events, hidden), (1, true));

    app.stop().await
}

#[tokio::test]
async fn a_card_nobody_answered_is_deleted() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (deck_id, card_id) = deck_with_card(&app, &teacher).await?;

    let card_uri = format!("/api/decks/{deck_id}/cards/{card_id}");
    let (status, _, _) = app.call("DELETE", &card_uri, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (left,): (i64,) = sqlx::query_as("SELECT count(*) FROM cards WHERE id = $1")
        .bind(card_id)
        .fetch_one(app.database.pool())
        .await?;
    assert_eq!(left, 0);

    app.stop().await
}

#[tokio::test]
async fn another_teachers_deck_is_not_found() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let (deck_id, card_id) = deck_with_card(&app, &teacher).await?;
    let password = common::PASSWORD.to_owned();
    auth::create_user(app.database.pool(), "stranger", password, Role::Teacher).await?;
    let stranger = app.login("stranger").await?;

    let uri = format!("/api/decks/{deck_id}/cards");
    let card_uri = format!("{uri}/{card_id}");
    let card = json!({ "front": "pear", "back": "груша" });
    let calls = [
        ("GET", uri.clone(), None),
        ("POST", uri, Some(json!({ "cards": [card.clone()] }))),
        ("PUT", card_uri.clone(), Some(card)),
        ("DELETE", card_uri, None),
    ];
    for (method, uri, body) in calls {
        let (status, _, _) = app.call(method, &uri, Some(&stranger), body).await?;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
    }
    assert_eq!(fronts(&app, &teacher, deck_id).await?, json!(["apple"]));

    app.stop().await
}
