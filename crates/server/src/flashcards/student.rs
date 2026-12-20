//! Student routes: the cards due now and the review of one card.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    Grade, Scheduler, TAG,
    grade::{self, Answer},
    internal_error,
    schedule::{CardMemory, Next},
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db, login,
};

/// Most cards `GET /api/cards/due` returns at once.
pub const DUE_LIMIT: i64 = 50;

/// The student routes with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(due_cards))
        .routes(routes!(review_card))
}

/// A card to review. The expected answer is included: the page needs it to
/// time the first correct letter.
#[derive(Serialize, ToSchema)]
struct DueCard {
    /// Card id, for the review.
    id: i64,
    /// The deck (topic) the card belongs to.
    deck_id: i64,
    /// Title of that deck.
    deck_title: String,
    /// When the teacher made the deck and gave it to the student (one step),
    /// RFC 3339 in UTC to the second, for example `2026-12-20T09:30:00Z`.
    #[schema(format = DateTime)]
    deck_created_at: String,
    /// The prompt, for example the English word.
    front: String,
    /// The expected answer.
    back: String,
}

/// Which cards to review.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct DueQuery {
    /// Only this deck (topic); all of the student's decks when absent.
    deck_id: Option<i64>,
}

/// Cards due now for the logged-in student: cards whose next review has
/// come, oldest first, then new cards, at most 50.
#[utoipa::path(
    get,
    path = "/api/cards/due",
    tag = TAG,
    params(DueQuery),
    responses(
        (status = OK, description = "Cards due now", body = Vec<DueCard>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
    ),
)]
async fn due_cards(
    auth: AuthSession,
    State(state): State<AppState>,
    Query(query): Query<DueQuery>,
) -> Result<Json<Vec<DueCard>>, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    let cards = sqlx::query_as!(
        DueCard,
        r#"SELECT c.id, d.id AS deck_id, d.title AS deck_title,
                  to_char(d.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
                      AS "deck_created_at!",
                  c.front, c.back
           FROM cards c
           JOIN decks d ON d.id = c.deck_id
           JOIN deck_students ds ON ds.deck_id = d.id AND ds.student_id = $1
           LEFT JOIN card_states s ON s.card_id = c.id AND s.student_id = $1
           WHERE c.hidden_at IS NULL
             AND ($2::bigint IS NULL OR d.id = $2) AND (s.due IS NULL OR s.due <= now())
           ORDER BY s.due NULLS LAST, c.id
           LIMIT $3"#,
        student.id,
        query.deck_id,
        DUE_LIMIT
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| internal_error("due cards", &error))?;
    Ok(Json(cards))
}

/// The student's answer to one card. No timer is shown: the times are
/// measured silently by the page.
#[derive(Deserialize, ToSchema)]
struct ReviewRequest {
    /// What the student typed.
    answer: String,
    /// Milliseconds from showing the card to the first correct letter;
    /// absent when no typed letter was correct.
    response_ms: Option<u32>,
    /// Milliseconds from showing the card to sending the answer.
    total_ms: u32,
}

/// What the review did.
#[derive(Serialize, ToSchema)]
struct ReviewResult {
    /// Whether the answer matched the card.
    correct: bool,
    /// The grade derived from correctness and time.
    grade: Grade,
    /// Days until the card is due again (a fraction after a wrong answer).
    interval_days: f32,
}

/// Records the answer as an event, grades it and schedules the card.
#[utoipa::path(
    post,
    path = "/api/cards/{id}/review",
    tag = TAG,
    params(("id" = i64, Path, description = "Card id")),
    request_body = ReviewRequest,
    responses(
        (status = OK, description = "The answer is recorded", body = ReviewResult),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
        (status = NOT_FOUND, description = "No such card in the student's decks"),
    ),
)]
async fn review_card(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(card_id): Path<i64>,
    Json(request): Json<ReviewRequest>,
) -> Result<Json<ReviewResult>, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    match review(&state.pool, &state.scheduler, student.id, card_id, &request).await {
        Ok(Some(result)) => Ok(Json(result)),
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(error) => Err(internal_error("review", &error)),
    }
}

/// The card's expected answer and the student's state of it before this
/// review.
struct Before {
    back: String,
    memory: Option<CardMemory>,
    /// Days since the previous review; `None` for a new card.
    elapsed_days: Option<f32>,
    reviews: i32,
}

/// Grades the answer, then writes the event and the new state in one
/// transaction; `None` when the card is not in the student's decks.
async fn review(
    pool: &PgPool,
    scheduler: &Scheduler,
    student_id: i64,
    card_id: i64,
    request: &ReviewRequest,
) -> Result<Option<ReviewResult>, db::Error> {
    let mut transaction = pool.begin().await?;
    let Some(before) = load_before(&mut transaction, student_id, card_id).await? else {
        return Ok(None);
    };
    let correct = grade::is_correct(&request.answer, &before.back);
    let response_ms = request.response_ms.map(saturating_i32);
    let answer = Answer {
        correct,
        response_ms,
        median_ms: median_ms(&mut transaction, scheduler, student_id).await?,
        same_day: before
            .elapsed_days
            .is_some_and(|days| f64::from(days) * 24.0 < scheduler.config.new_day_hours),
        previous_correct_ms: previous_correct_ms(&mut transaction, student_id, card_id).await?,
    };
    let grade = grade::grade(&answer, &scheduler.config);
    let next = scheduler.next(before.memory, before.elapsed_days.unwrap_or(0.0), grade)?;
    sqlx::query!(
        "INSERT INTO answer_events
             (student_id, card_id, mode, answer, correct, response_ms, total_ms, grade)
         VALUES ($1, $2, 'flashcards', $3, $4, $5, $6, $7)",
        student_id,
        card_id,
        request.answer,
        correct,
        response_ms,
        saturating_i32(request.total_ms),
        grade.as_str()
    )
    .execute(&mut *transaction)
    .await?;
    save_state(
        &mut transaction,
        student_id,
        card_id,
        &next,
        before.reviews + 1,
    )
    .await?;
    transaction.commit().await?;
    Ok(Some(ReviewResult {
        correct,
        grade,
        interval_days: next.interval_days,
    }))
}

/// `value` as a Postgres `integer`, capped at its maximum.
fn saturating_i32(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// The card and the student's state of it; `None` when the card is not in
/// one of the student's decks or was removed from it.
async fn load_before(
    transaction: &mut sqlx::PgTransaction<'_>,
    student_id: i64,
    card_id: i64,
) -> Result<Option<Before>, db::Error> {
    let row = sqlx::query!(
        r#"SELECT c.back, s.stability AS "stability?", s.difficulty AS "difficulty?",
                  s.stability_fast AS "stability_fast?", s.reviews AS "reviews?",
                  (EXTRACT(EPOCH FROM now() - s.last_review_at) / 86400)::real AS elapsed_days
           FROM cards c
           JOIN deck_students ds ON ds.deck_id = c.deck_id AND ds.student_id = $1
           LEFT JOIN card_states s ON s.card_id = c.id AND s.student_id = $1
           WHERE c.id = $2 AND c.hidden_at IS NULL"#,
        student_id,
        card_id
    )
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(row.map(|row| Before {
        back: row.back,
        memory: match (row.stability, row.difficulty, row.stability_fast) {
            (Some(stability), Some(difficulty), Some(stability_fast)) => Some(CardMemory {
                stability,
                difficulty,
                stability_fast,
            }),
            _ => None,
        },
        elapsed_days: row.elapsed_days,
        reviews: row.reviews.unwrap_or(0),
    }))
}

/// The student's median time to the first correct letter over correct,
/// undistracted flashcard answers; `None` while there are fewer than
/// `min_timed_answers` of them.
async fn median_ms(
    transaction: &mut sqlx::PgTransaction<'_>,
    scheduler: &Scheduler,
    student_id: i64,
) -> Result<Option<f64>, db::Error> {
    let row = sqlx::query!(
        r#"SELECT count(*) AS "answers!",
                  percentile_cont(0.5) WITHIN GROUP (ORDER BY response_ms) AS median
           FROM answer_events
           WHERE student_id = $1 AND mode = 'flashcards' AND correct AND response_ms <= $2"#,
        student_id,
        scheduler.config.distraction_ms
    )
    .fetch_one(&mut **transaction)
    .await?;
    Ok(row
        .median
        .filter(|_| row.answers >= scheduler.config.min_timed_answers))
}

/// Time to the first correct letter in the previous review of the card, if
/// that review was correct.
async fn previous_correct_ms(
    transaction: &mut sqlx::PgTransaction<'_>,
    student_id: i64,
    card_id: i64,
) -> Result<Option<i32>, db::Error> {
    let previous = sqlx::query!(
        "SELECT correct, response_ms FROM answer_events
         WHERE student_id = $1 AND card_id = $2
         ORDER BY answered_at DESC, id DESC
         LIMIT 1",
        student_id,
        card_id
    )
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(previous
        .filter(|row| row.correct)
        .and_then(|row| row.response_ms))
}

/// Writes the state after the review; the card is due `interval_days` from
/// now.
async fn save_state(
    transaction: &mut sqlx::PgTransaction<'_>,
    student_id: i64,
    card_id: i64,
    next: &Next,
    reviews: i32,
) -> Result<(), db::Error> {
    sqlx::query!(
        "INSERT INTO card_states
             (student_id, card_id, stability, difficulty, stability_fast, due, last_review_at, reviews)
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(secs => $6), now(), $7)
         ON CONFLICT (student_id, card_id) DO UPDATE SET
             stability = EXCLUDED.stability,
             difficulty = EXCLUDED.difficulty,
             stability_fast = EXCLUDED.stability_fast,
             due = EXCLUDED.due,
             last_review_at = EXCLUDED.last_review_at,
             reviews = EXCLUDED.reviews",
        student_id,
        card_id,
        next.memory.stability,
        next.memory.difficulty,
        next.memory.stability_fast,
        f64::from(next.interval_days) * 86_400.0,
        reviews
    )
    .execute(&mut **transaction)
    .await?;
    Ok(())
}
