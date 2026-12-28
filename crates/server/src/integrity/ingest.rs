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
    events::{
        Batch, EventInput, InputStats, MAX_PER_ATTEMPT, VIEW_KINDS, validate, within_view_budget,
    },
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
    /// Not the student's attempt, or an item or a part outside its exam.
    NotFound,
    /// The attempt holds too many events the rules read already.
    Full,
}

/// Keeps what the runner page recorded during the attempt: leaving the
/// tab, losing focus, answer moments, pastes, text that came in without
/// typing, page loads, moves between parts, questions opened, paragraphs
/// of a long text on screen, the device's screen, and the page's
/// translation by the browser starting and ending. An event sent again
/// (same page and number) is kept once. Taken also after the time stopped:
/// the page sends what it could not send before. Past 8 000 moves, opens
/// and paragraphs, those are skipped and the rest of the batch is kept.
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
        (status = NOT_FOUND, description = "No such attempt of the student, or an item or a part outside its exam"),
        (status = PAYLOAD_TOO_LARGE, description = "The attempt holds 20 000 events other than moves, opens and paragraphs already"),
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

/// Writes `batch` to attempt `id` when it is `student`'s, its items and
/// parts are of the attempt's exam and the attempt has room.
async fn keep(
    state: &AppState,
    id: i64,
    student: i64,
    batch: &Batch,
    user_agent: Option<&str>,
) -> Result<Outcome, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let Some(version) = sqlx::query_scalar!(
        "SELECT version_id FROM exam_attempts
         WHERE id = $1 AND student_id = $2 AND replaced_at IS NULL",
        id,
        student
    )
    .fetch_optional(&mut *transaction)
    .await?
    else {
        return Ok(Outcome::NotFound);
    };
    if !items_of_version(&mut transaction, version, &batch.events).await?
        || !sections_of_version(&mut transaction, version, &batch.events).await?
    {
        return Ok(Outcome::NotFound);
    }
    let Some(events) = with_room(&mut transaction, id, &batch.events).await? else {
        return Ok(Outcome::Full);
    };
    if !events.is_empty() {
        insert(&mut transaction, id, &batch.page, &events, user_agent).await?;
    }
    transaction.commit().await?;
    Ok(Outcome::Kept)
}

/// The events of `events` attempt `id` has room for: none (`None`) when
/// the events the rules read would pass [`MAX_PER_ATTEMPT`], else all but
/// the view events past their own budget.
async fn with_room<'batch>(
    connection: &mut PgConnection,
    id: i64,
    events: &'batch [EventInput],
) -> Result<Option<Vec<&'batch EventInput>>, db::Error> {
    let views = VIEW_KINDS
        .iter()
        .map(to_text)
        .collect::<Result<Vec<_>, _>>()?;
    let held = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE kind = ANY($2)) AS "views!",
                  count(*) FILTER (WHERE NOT kind = ANY($2)) AS "others!"
           FROM integrity_events WHERE attempt_id = $1"#,
        id,
        &views
    )
    .fetch_one(connection)
    .await?;
    let others = events.iter().filter(|event| !event.kind.is_view()).count();
    if held.others + i64::try_from(others)? > MAX_PER_ATTEMPT {
        return Ok(None);
    }
    let kept = within_view_budget(events, held.views);
    if kept.len() < events.len() {
        tracing::warn!(
            attempt = id,
            skipped = events.len() - kept.len(),
            "integrity: view events past their budget skipped"
        );
    }
    Ok(Some(kept))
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

/// Whether every part the events name is a section of exam `version`.
async fn sections_of_version(
    connection: &mut PgConnection,
    version: i64,
    events: &[EventInput],
) -> Result<bool, sqlx::Error> {
    let mut sections: Vec<i64> = events.iter().filter_map(|event| event.section_id).collect();
    sections.sort_unstable();
    sections.dedup();
    if sections.is_empty() {
        return Ok(true);
    }
    let found = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM exam_sections
           WHERE version_id = $1 AND id = ANY($2)"#,
        version,
        &sections
    )
    .fetch_one(connection)
    .await?;
    Ok(usize::try_from(found).is_ok_and(|found| found == sections.len()))
}

/// The column of `field` over `events`.
fn column<T>(events: &[&EventInput], field: impl Fn(&EventInput) -> T) -> Vec<T> {
    events.iter().map(|event| field(event)).collect()
}

/// The counts of an `input_stats` event as one text, "1,2,3,4,5,6,7": a
/// one-dimensional array per event cannot go through `unnest`, which
/// flattens an array of arrays.
fn stats_text(stats: InputStats) -> String {
    stats.to_array().map(|number| number.to_string()).join(",")
}

/// Inserts `events` of page `page`; one already kept (same page and
/// number) is skipped. The User-Agent goes with the page loads only.
async fn insert(
    connection: &mut PgConnection,
    attempt: i64,
    page: &str,
    events: &[&EventInput],
    user_agent: Option<&str>,
) -> Result<(), db::Error> {
    let kinds = events
        .iter()
        .map(|event| to_text(&event.kind))
        .collect::<Result<Vec<_>, _>>()?;
    sqlx::query!(
        "INSERT INTO integrity_events
             (attempt_id, page, seq, kind, page_ms, item_id, chars, input_type, scripted,
              device, user_agent, section_id, model, screen_w, screen_h, dpr_pct, para_from,
              para_to, refused_text, translated_to, detected_by, input_stats, received_at)
         SELECT $1, $2, e.seq, e.kind, e.page_ms, e.item_id, e.chars, e.input_type, e.scripted,
                e.device, CASE WHEN e.kind = 'page_load' THEN $3 END, e.section_id, e.model,
                e.screen_w, e.screen_h, e.dpr_pct, e.para_from, e.para_to, e.refused_text,
                e.translated_to, e.detected_by, string_to_array(e.input_stats, ',')::int[], now()
         FROM unnest($4::int[], $5::text[], $6::bigint[], $7::bigint[], $8::int[], $9::text[],
                     $10::bool[], $11::text[], $12::bigint[], $13::text[], $14::int[],
                     $15::int[], $16::smallint[], $17::smallint[], $18::smallint[], $19::text[],
                     $20::text[], $21::text[], $22::text[])
              AS e(seq, kind, page_ms, item_id, chars, input_type, scripted, device,
                   section_id, model, screen_w, screen_h, dpr_pct, para_from, para_to,
                   refused_text, translated_to, detected_by, input_stats)
         ON CONFLICT (attempt_id, page, seq) DO NOTHING",
        attempt,
        page,
        user_agent,
        &column(events, |event| event.seq),
        &kinds,
        &column(events, |event| event.page_ms),
        &column(events, |event| event.item_id) as &[Option<i64>],
        &column(events, |event| event.chars) as &[Option<i32>],
        &column(events, |event| event.input_type.clone()) as &[Option<String>],
        &column(events, |event| event.scripted) as &[Option<bool>],
        &column(events, |event| event.device.clone()) as &[Option<String>],
        &column(events, |event| event.section_id) as &[Option<i64>],
        &column(events, |event| event.model.clone()) as &[Option<String>],
        &column(events, |event| event.screen_w) as &[Option<i32>],
        &column(events, |event| event.screen_h) as &[Option<i32>],
        &column(events, |event| event.dpr_pct) as &[Option<i16>],
        &column(events, |event| event.para_from) as &[Option<i16>],
        &column(events, |event| event.para_to) as &[Option<i16>],
        &column(events, |event| event.refused_text.clone()) as &[Option<String>],
        &column(events, |event| event.translated_to.clone()) as &[Option<String>],
        &column(events, |event| event.detected_by.clone()) as &[Option<String>],
        &column(events, |event| event.input_stats.map(stats_text)) as &[Option<String>],
    )
    .execute(connection)
    .await?;
    Ok(())
}
