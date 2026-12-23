//! `POST /api/my/attempts/{id}/events`: the runner page's events, kept
//! once each.

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
};
use sqlx::PgConnection;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    events::{Batch, EventInput, MAX_PER_ATTEMPT, validate},
    internal_error,
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db,
    exams::content::to_text,
    login,
};

/// Longest User-Agent kept, in characters.
const MAX_USER_AGENT: usize = 512;

/// The student's route of events.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(record_events))
}

/// What became of a batch.
enum Outcome {
    /// Kept (events sent before are kept once).
    Kept,
    /// Not the student's attempt, or an item outside its exam.
    NotFound,
    /// The attempt holds too many events already.
    Full,
}

/// Keeps what the runner page recorded during the attempt: leaving the
/// tab, losing focus, answer moments, pastes, text that came in without
/// typing, page loads. An event sent again (same page and number) is kept
/// once. Taken also after the time stopped: the page sends what it could
/// not send before.
#[utoipa::path(
    post,
    path = "/api/my/attempts/{id}/events",
    tag = TAG,
    params(("id" = i64, Path, description = "Attempt id")),
    request_body = Batch,
    responses(
        (status = NO_CONTENT, description = "Kept"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a student"),
        (status = NOT_FOUND, description = "No such attempt of the student, or an item outside its exam"),
        (status = PAYLOAD_TOO_LARGE, description = "The attempt holds 20 000 events already"),
        (status = UNPROCESSABLE_ENTITY, description = "An event breaks the rules of its kind"),
    ),
)]
async fn record_events(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(batch): Json<Batch>,
) -> Result<StatusCode, StatusCode> {
    let student = login::require(&auth, Role::Student).await?;
    if let Err(invalid) = validate(&batch) {
        tracing::warn!(
            attempt = id,
            ?invalid,
            "integrity: a batch of events refused"
        );
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(|agent| agent.chars().take(MAX_USER_AGENT).collect::<String>());
    match keep(&state, id, student.id, &batch, user_agent.as_deref()).await {
        Ok(Outcome::Kept) => Ok(StatusCode::NO_CONTENT),
        Ok(Outcome::NotFound) => Err(StatusCode::NOT_FOUND),
        Ok(Outcome::Full) => Err(StatusCode::PAYLOAD_TOO_LARGE),
        Err(error) => Err(internal_error("record events", &*error)),
    }
}

/// Writes `batch` to attempt `id` when it is `student`'s, its items are of
/// the attempt's exam and the attempt has room.
async fn keep(
    state: &AppState,
    id: i64,
    student: i64,
    batch: &Batch,
    user_agent: Option<&str>,
) -> Result<Outcome, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let Some(version) = sqlx::query_scalar!(
        "SELECT version_id FROM exam_attempts WHERE id = $1 AND student_id = $2",
        id,
        student
    )
    .fetch_optional(&mut *transaction)
    .await?
    else {
        return Ok(Outcome::NotFound);
    };
    if !items_of_version(&mut transaction, version, &batch.events).await? {
        return Ok(Outcome::NotFound);
    }
    let held = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM integrity_events WHERE attempt_id = $1"#,
        id
    )
    .fetch_one(&mut *transaction)
    .await?;
    if held + i64::try_from(batch.events.len())? > MAX_PER_ATTEMPT {
        return Ok(Outcome::Full);
    }
    insert(&mut transaction, id, batch, user_agent).await?;
    transaction.commit().await?;
    Ok(Outcome::Kept)
}

/// Whether every item the events name is an item of exam `version`.
async fn items_of_version(
    connection: &mut PgConnection,
    version: i64,
    events: &[EventInput],
) -> Result<bool, sqlx::Error> {
    let mut items: Vec<i64> = events.iter().filter_map(|event| event.item_id).collect();
    items.sort_unstable();
    items.dedup();
    if items.is_empty() {
        return Ok(true);
    }
    let found = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM exam_items i
           JOIN exam_sections s ON s.id = i.section_id
           WHERE s.version_id = $1 AND i.id = ANY($2)"#,
        version,
        &items
    )
    .fetch_one(connection)
    .await?;
    Ok(usize::try_from(found).is_ok_and(|found| found == items.len()))
}

/// Inserts the events of `batch`; one already kept (same page and number)
/// is skipped. The User-Agent goes with the page loads only.
async fn insert(
    connection: &mut PgConnection,
    attempt: i64,
    batch: &Batch,
    user_agent: Option<&str>,
) -> Result<(), db::Error> {
    let events = &batch.events;
    let kinds = events
        .iter()
        .map(|event| to_text(&event.kind))
        .collect::<Result<Vec<_>, _>>()?;
    let seqs: Vec<i32> = events.iter().map(|event| event.seq).collect();
    let page_ms: Vec<i64> = events.iter().map(|event| event.page_ms).collect();
    let items: Vec<Option<i64>> = events.iter().map(|event| event.item_id).collect();
    let chars: Vec<Option<i32>> = events.iter().map(|event| event.chars).collect();
    let input_types: Vec<Option<String>> = events
        .iter()
        .map(|event| event.input_type.clone())
        .collect();
    let scripted: Vec<Option<bool>> = events.iter().map(|event| event.scripted).collect();
    let devices: Vec<Option<String>> = events.iter().map(|event| event.device.clone()).collect();
    sqlx::query!(
        "INSERT INTO integrity_events
             (attempt_id, page, seq, kind, page_ms, item_id, chars, input_type, scripted,
              device, user_agent, received_at)
         SELECT $1, $2, e.seq, e.kind, e.page_ms, e.item_id, e.chars, e.input_type, e.scripted,
                e.device, CASE WHEN e.kind = 'page_load' THEN $3 END, now()
         FROM unnest($4::int[], $5::text[], $6::bigint[], $7::bigint[], $8::int[], $9::text[],
                     $10::bool[], $11::text[])
              AS e(seq, kind, page_ms, item_id, chars, input_type, scripted, device)
         ON CONFLICT (attempt_id, page, seq) DO NOTHING",
        attempt,
        batch.page,
        user_agent,
        &seqs,
        &kinds,
        &page_ms,
        &items as &[Option<i64>],
        &chars as &[Option<i32>],
        &input_types as &[Option<String>],
        &scripted as &[Option<bool>],
        &devices as &[Option<String>],
    )
    .execute(connection)
    .await?;
    Ok(())
}
