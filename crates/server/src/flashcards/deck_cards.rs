//! Teacher routes of one deck's cards: list, add (one or many at once),
//! change and remove. Cards are typed by the teacher or read from a file the
//! teacher previewed in the browser, so they need no approval step.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{TAG, internal_error};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db, login,
};

/// Most cards one request may add: a long word list from a file fits, a
/// runaway file does not.
const MAX_NEW_CARDS: usize = 1000;

/// The routes of a deck's cards with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_cards, add_cards))
        .routes(routes!(change_card, remove_card))
}

/// A card in a deck.
#[derive(Serialize, ToSchema)]
struct Card {
    /// Card id.
    id: i64,
    /// The prompt, for example the English word.
    front: String,
    /// The expected answer.
    back: String,
}

/// The two sides of a card, for a new card or a change.
#[derive(Deserialize, ToSchema)]
struct CardText {
    /// The prompt, for example the English word; not empty.
    front: String,
    /// The expected answer; not empty.
    back: String,
}

impl CardText {
    /// Both sides without surrounding whitespace; `None` when one is empty.
    fn trimmed(&self) -> Option<(&str, &str)> {
        let (front, back) = (self.front.trim(), self.back.trim());
        (!front.is_empty() && !back.is_empty()).then_some((front, back))
    }
}

/// Cards to add, in order.
#[derive(Deserialize, ToSchema)]
struct NewCards {
    /// From 1 to 1000 cards, each with both sides.
    cards: Vec<CardText>,
}

/// Ids of the added cards, in the order they were sent.
#[derive(Serialize, ToSchema)]
struct AddedCards {
    /// The new cards' ids.
    ids: Vec<i64>,
}

/// The cards of one of the logged-in teacher's decks, oldest first; removed
/// cards are left out.
#[utoipa::path(
    get,
    path = "/api/decks/{id}/cards",
    tag = TAG,
    params(("id" = i64, Path, description = "Deck id")),
    responses(
        (status = OK, description = "The deck's cards", body = Vec<Card>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such deck of this teacher"),
    ),
)]
async fn list_cards(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(deck_id): Path<i64>,
) -> Result<Json<Vec<Card>>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let owns = owns_deck(&state.pool, teacher.id, deck_id)
        .await
        .map_err(|error| internal_error("list cards", &error))?;
    if !owns {
        return Err(StatusCode::NOT_FOUND);
    }
    sqlx::query_as!(
        Card,
        "SELECT id, front, back FROM cards
         WHERE deck_id = $1 AND hidden_at IS NULL
         ORDER BY id",
        deck_id
    )
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(|error| internal_error("list cards", &error))
}

/// Whether the deck exists and belongs to the teacher.
async fn owns_deck(pool: &PgPool, teacher_id: i64, deck_id: i64) -> Result<bool, db::Error> {
    let owns = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM decks WHERE id = $1 AND teacher_id = $2) AS "owns!""#,
        deck_id,
        teacher_id
    )
    .fetch_one(pool)
    .await?;
    Ok(owns)
}

/// Adds cards to one of the logged-in teacher's decks: all of them, in
/// order, or none.
#[utoipa::path(
    post,
    path = "/api/decks/{id}/cards",
    tag = TAG,
    params(("id" = i64, Path, description = "Deck id")),
    request_body = NewCards,
    responses(
        (status = CREATED, description = "The cards are added", body = AddedCards),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such deck of this teacher"),
        (status = UNPROCESSABLE_ENTITY, description = "No cards, more than 1000, or an empty side"),
    ),
)]
async fn add_cards(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(deck_id): Path<i64>,
    Json(new): Json<NewCards>,
) -> Result<(StatusCode, Json<AddedCards>), StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    if new.cards.is_empty() || new.cards.len() > MAX_NEW_CARDS {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let sides: Option<(Vec<&str>, Vec<&str>)> = new.cards.iter().map(CardText::trimmed).collect();
    let (fronts, backs) = sides.ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
    let ids = sqlx::query_scalar!(
        "INSERT INTO cards (deck_id, front, back)
         SELECT d.id, new.front, new.back
         FROM decks d,
              UNNEST($3::text[], $4::text[]) WITH ORDINALITY AS new (front, back, position)
         WHERE d.id = $1 AND d.teacher_id = $2
         ORDER BY new.position
         RETURNING id",
        deck_id,
        teacher.id,
        &fronts as &[&str],
        &backs as &[&str]
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("add cards", &error))?;
    if ids.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok((StatusCode::CREATED, Json(AddedCards { ids })))
}

/// Changes the word and the translation of a card in one of the logged-in
/// teacher's decks. Students' memory of the card is kept.
#[utoipa::path(
    put,
    path = "/api/decks/{id}/cards/{card_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Deck id"),
        ("card_id" = i64, Path, description = "Card id"),
    ),
    request_body = CardText,
    responses(
        (status = NO_CONTENT, description = "The card is changed"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such card in a deck of this teacher"),
        (status = UNPROCESSABLE_ENTITY, description = "Empty front or back"),
    ),
)]
async fn change_card(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((deck_id, card_id)): Path<(i64, i64)>,
    Json(card): Json<CardText>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let (front, back) = card.trimmed().ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
    let changed = sqlx::query!(
        "UPDATE cards c SET front = $4, back = $5
         FROM decks d
         WHERE c.id = $3 AND c.deck_id = $1 AND c.hidden_at IS NULL
           AND d.id = c.deck_id AND d.teacher_id = $2",
        deck_id,
        teacher.id,
        card_id,
        front,
        back
    )
    .execute(&state.pool)
    .await
    .map_err(|error| internal_error("change card", &error))?
    .rows_affected();
    if changed == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a card from one of the logged-in teacher's decks. A card nobody
/// answered is deleted; an answered one is hidden, so its answer events
/// keep pointing at it.
#[utoipa::path(
    delete,
    path = "/api/decks/{id}/cards/{card_id}",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Deck id"),
        ("card_id" = i64, Path, description = "Card id"),
    ),
    responses(
        (status = NO_CONTENT, description = "The card is removed"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such card in a deck of this teacher"),
    ),
)]
async fn remove_card(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((deck_id, card_id)): Path<(i64, i64)>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let removed = delete_or_hide(&state.pool, teacher.id, deck_id, card_id)
        .await
        .map_err(|error| internal_error("remove card", &error))?;
    if removed {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

/// Deletes the card if nobody answered it, hides it otherwise; `false` when
/// it is not a visible card of the teacher's deck.
async fn delete_or_hide(
    pool: &PgPool,
    teacher_id: i64,
    deck_id: i64,
    card_id: i64,
) -> Result<bool, db::Error> {
    let mut transaction = pool.begin().await?;
    let deleted = sqlx::query!(
        "DELETE FROM cards c USING decks d
         WHERE c.id = $3 AND c.deck_id = $1 AND c.hidden_at IS NULL
           AND d.id = c.deck_id AND d.teacher_id = $2
           AND NOT EXISTS (SELECT 1 FROM answer_events e WHERE e.card_id = c.id)",
        deck_id,
        teacher_id,
        card_id
    )
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    let hidden = if deleted == 0 {
        sqlx::query!(
            "UPDATE cards c SET hidden_at = now()
             FROM decks d
             WHERE c.id = $3 AND c.deck_id = $1 AND c.hidden_at IS NULL
               AND d.id = c.deck_id AND d.teacher_id = $2",
            deck_id,
            teacher_id,
            card_id
        )
        .execute(&mut *transaction)
        .await?
        .rows_affected()
    } else {
        0
    };
    transaction.commit().await?;
    Ok(deleted + hidden > 0)
}
