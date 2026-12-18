//! Teacher routes: the students, the teacher's decks, a new deck and a new
//! card. Cards are typed by the teacher, so they need no approval step.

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

/// The teacher routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_students))
        .routes(routes!(list_decks, create_deck))
        .routes(routes!(add_card))
}

/// A student account a deck can be given to.
#[derive(Serialize, ToSchema)]
struct Student {
    /// User id.
    id: i64,
    /// Login name.
    username: String,
}

/// Every student, by username.
#[utoipa::path(
    get,
    path = "/api/students",
    tag = TAG,
    responses(
        (status = OK, description = "All students", body = Vec<Student>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn list_students(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<Student>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    sqlx::query_as!(
        Student,
        "SELECT id, username FROM users WHERE role = 'student' ORDER BY lower(username)"
    )
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(|error| internal_error("list students", &error))
}

/// A deck (topic) of the logged-in teacher.
#[derive(Serialize, ToSchema)]
struct Deck {
    /// Deck id.
    id: i64,
    /// Topic, as the students see it.
    title: String,
    /// Students who study the deck.
    student_ids: Vec<i64>,
    /// Number of cards in the deck.
    cards: i64,
}

/// The logged-in teacher's decks, newest first.
#[utoipa::path(
    get,
    path = "/api/decks",
    tag = TAG,
    responses(
        (status = OK, description = "The teacher's decks", body = Vec<Deck>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn list_decks(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<Deck>>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    sqlx::query_as!(
        Deck,
        r#"SELECT d.id, d.title,
                  ARRAY(SELECT student_id FROM deck_students WHERE deck_id = d.id
                        ORDER BY student_id) AS "student_ids!",
                  (SELECT count(*) FROM cards WHERE deck_id = d.id) AS "cards!"
           FROM decks d
           WHERE d.teacher_id = $1
           ORDER BY d.id DESC"#,
        teacher.id
    )
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(|error| internal_error("list decks", &error))
}

/// A new deck and who studies it.
#[derive(Deserialize, ToSchema)]
struct NewDeck {
    /// Topic, not empty.
    title: String,
    /// Students who study the deck; every id must be a student.
    student_ids: Vec<i64>,
}

/// Id of a created deck or card.
#[derive(Serialize, ToSchema)]
struct Created {
    /// The new row's id.
    id: i64,
}

/// Creates a deck of the logged-in teacher and gives it to the students.
#[utoipa::path(
    post,
    path = "/api/decks",
    tag = TAG,
    request_body = NewDeck,
    responses(
        (status = CREATED, description = "The deck is created", body = Created),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = UNPROCESSABLE_ENTITY, description = "Empty title, or an id that is not a student"),
    ),
)]
async fn create_deck(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(deck): Json<NewDeck>,
) -> Result<(StatusCode, Json<Created>), StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let title = deck.title.trim();
    if title.is_empty() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    match insert_deck(&state.pool, teacher.id, title, &deck.student_ids).await {
        Ok(Some(id)) => Ok((StatusCode::CREATED, Json(Created { id }))),
        Ok(None) => Err(StatusCode::UNPROCESSABLE_ENTITY),
        Err(error) => Err(internal_error("create deck", &error)),
    }
}

/// Inserts the deck and its students in one transaction; `None` (and
/// nothing written) when an id is not a student.
async fn insert_deck(
    pool: &PgPool,
    teacher_id: i64,
    title: &str,
    student_ids: &[i64],
) -> Result<Option<i64>, db::Error> {
    let mut transaction = pool.begin().await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO decks (teacher_id, title) VALUES ($1, $2) RETURNING id",
        teacher_id,
        title
    )
    .fetch_one(&mut *transaction)
    .await?;
    let mut unique_ids = student_ids.to_vec();
    unique_ids.sort_unstable();
    unique_ids.dedup();
    let added = sqlx::query!(
        "INSERT INTO deck_students (deck_id, student_id)
         SELECT $1, id FROM users WHERE id = ANY($2) AND role = 'student'",
        id,
        &unique_ids
    )
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    if usize::try_from(added).ok() != Some(unique_ids.len()) {
        // Dropping the transaction rolls the deck back.
        return Ok(None);
    }
    transaction.commit().await?;
    Ok(Some(id))
}

/// A new card.
#[derive(Deserialize, ToSchema)]
struct NewCard {
    /// The prompt, for example the English word; not empty.
    front: String,
    /// The expected answer; not empty.
    back: String,
}

/// Adds a card to one of the logged-in teacher's decks.
#[utoipa::path(
    post,
    path = "/api/decks/{id}/cards",
    tag = TAG,
    params(("id" = i64, Path, description = "Deck id")),
    request_body = NewCard,
    responses(
        (status = CREATED, description = "The card is added", body = Created),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such deck of this teacher"),
        (status = UNPROCESSABLE_ENTITY, description = "Empty front or back"),
    ),
)]
async fn add_card(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(deck_id): Path<i64>,
    Json(card): Json<NewCard>,
) -> Result<(StatusCode, Json<Created>), StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let (front, back) = (card.front.trim(), card.back.trim());
    if front.is_empty() || back.is_empty() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let id = sqlx::query_scalar!(
        "INSERT INTO cards (deck_id, front, back)
         SELECT id, $3, $4 FROM decks WHERE id = $1 AND teacher_id = $2
         RETURNING id",
        deck_id,
        teacher.id,
        front,
        back
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| internal_error("add card", &error))?;
    let id = id.ok_or(StatusCode::NOT_FOUND)?;
    Ok((StatusCode::CREATED, Json(Created { id })))
}
