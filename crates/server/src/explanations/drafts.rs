//! The drafts of explanations: queued on random published items, listed for
//! the teacher until each is marked, and the teacher's mark with the texts
//! it approves.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error,
    prompt::{Basis, KIND, Length, Texts, basis, check, prompt, shown_language},
    stats::{Reason, Reviewed, Stats, stats},
};
use crate::{
    AppState,
    ai::{jobs::enqueue, settings::FeedbackLanguage},
    auth::{AuthSession, Role},
    db,
    exams::{
        Section,
        content::{Level, Stimulus, from_text},
        exam::ExamItem,
        item::Item,
        papers::paper_for,
    },
    grading::writing::words,
    login,
    results::writing::{AiState, nonce},
};

/// Most drafts one request asks for.
const MOST_DRAFTS: usize = 50;

/// The teacher's routes of the drafts with their OpenAPI operations.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_explanations))
        .routes(routes!(ask_drafts))
        .routes(routes!(review_draft))
}

/// A published item the AI can explain, with no draft that did not fail.
struct Candidate {
    /// The exam.
    exam_id: i64,
    /// The item.
    item_id: i64,
    /// `COALESCE(lineage, id)` of the item.
    line: i64,
    /// Where it is, such as "Reading Part 2, question 3".
    place: String,
    /// What the AI is shown.
    basis: Basis,
}

/// The published items the AI can explain that have no draft yet, other
/// than a failed one, in a random order.
async fn candidates(connection: &mut PgConnection) -> Result<Vec<Candidate>, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT c.exam_id AS "exam_id!", c.level AS "level!", c.title AS "title!",
                  c.skill AS "skill!", c.stimulus AS "stimulus!", c.id AS "id!",
                  c.content AS "content!", c.line AS "line!", c.number AS "number!"
           FROM (SELECT v.exam_id, v.level, s.title, s.skill, s.stimulus, i.id, i.content,
                        COALESCE(i.lineage, i.id) AS line,
                        row_number() OVER (PARTITION BY s.id ORDER BY i.position) AS number
                 FROM exam_items i
                 JOIN exam_sections s ON s.id = i.section_id
                 JOIN exam_versions v ON v.id = s.version_id
                 WHERE v.state = 'published') c
           WHERE NOT EXISTS (SELECT 1 FROM explanation_jobs e JOIN ai_jobs j ON j.id = e.job_id
                             WHERE e.exam_id = c.exam_id AND e.line = c.line
                               AND j.status <> 'failed' AND e.withdrawn_at IS NULL)
           ORDER BY random()"#
    )
    .fetch_all(connection)
    .await?;
    let mut found = Vec::new();
    for row in rows {
        let level: Level = from_text(&row.level)?;
        let stimulus: Stimulus = serde_json::from_value(row.stimulus)?;
        let mut item: Item = serde_json::from_value(row.content)?;
        item.for_level(level);
        if let Some(basis) = basis(level, from_text(&row.skill)?, &stimulus, &item) {
            found.push(Candidate {
                exam_id: row.exam_id,
                item_id: row.id,
                line: row.line,
                place: format!("{}, question {}", row.title, row.number),
                basis,
            });
        }
    }
    Ok(found)
}

/// A length drawn at random.
fn random_length() -> Result<Length, db::Error> {
    let mut byte = [0_u8; 1];
    getrandom::fill(&mut byte).map_err(|error| format!("no random numbers: {error}"))?;
    Ok(if byte[0] % 2 == 0 {
        Length::Short
    } else {
        Length::Full
    })
}

/// Queues a draft on each of at most `count` random items the AI can
/// explain, asked for by `teacher`; how many it queued. The school's
/// settings row is held, so two teachers asking at once do not draft one
/// item twice.
async fn queue_random(
    connection: &mut PgConnection,
    count: usize,
    teacher: i64,
) -> Result<usize, db::Error> {
    let code = sqlx::query_scalar!("SELECT feedback_language FROM school_settings FOR UPDATE")
        .fetch_one(&mut *connection)
        .await?;
    let school = stored_language(&code)?;
    let chosen: Vec<Candidate> = candidates(connection)
        .await?
        .into_iter()
        .take(count)
        .collect();
    for candidate in &chosen {
        let length = random_length()?;
        let language = shown_language(candidate.basis.level, school);
        let input = json!({
            "prompt": prompt(&candidate.basis, &candidate.place, length, &nonce()?),
            "length": length,
            "most_words": length.target(),
        });
        let job = enqueue(&mut *connection, KIND, &input).await?;
        sqlx::query!(
            "INSERT INTO explanation_jobs
                 (job_id, exam_id, item_id, line, basis, length, language, asked_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            job,
            candidate.exam_id,
            candidate.item_id,
            candidate.line,
            serde_json::to_value(&candidate.basis)?,
            length.as_str(),
            language.as_str(),
            teacher
        )
        .execute(&mut *connection)
        .await?;
        tracing::info!(
            job,
            item = candidate.item_id,
            "explanation queued for the AI"
        );
    }
    Ok(chosen.len())
}

/// `result` of job `job` as it is stored: three texts within the length the
/// job asked for, trimmed; else why not, for the provider.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn check_result(
    connection: &mut PgConnection,
    job: i64,
    result: &Value,
) -> Result<Result<Value, String>, db::Error> {
    let Some(code) =
        sqlx::query_scalar!("SELECT length FROM explanation_jobs WHERE job_id = $1", job)
            .fetch_optional(connection)
            .await?
    else {
        return Ok(Err("the job explains no item".to_owned()));
    };
    let length = stored_length(&code)?;
    Ok(match check(length, result) {
        Ok(texts) => Ok(serde_json::to_value(texts)?),
        Err(reason) => Err(reason),
    })
}

/// The teacher's mark of a draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Review {
    /// The teacher is satisfied with the AI's text as it is.
    pub satisfied: bool,
    /// Why not, when unsatisfied.
    pub reason: Option<Reason>,
    /// What is wrong, in the teacher's words, when unsatisfied.
    pub comment: Option<String>,
    /// The texts approved: the AI's when satisfied, the teacher's
    /// correction otherwise; none when the draft is not used.
    pub approved: Option<Texts>,
}

/// A draft of an explanation, for the teacher to mark.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Draft {
    /// Its job.
    pub job_id: i64,
    /// Where the AI's job stands.
    pub ai: AiState,
    /// The model that wrote it.
    pub model_id: Option<String>,
    /// Why the last provider failed, when every one did.
    pub error: Option<String>,
    /// The length it was asked for.
    pub length: Length,
    /// The language the teacher judges it in.
    pub language: FeedbackLanguage,
    /// The AI's texts, once done.
    pub texts: Option<Texts>,
    /// Words of the AI's text in `language`.
    pub words: Option<usize>,
    /// The exam.
    pub exam_id: i64,
    /// The exam's title in that version.
    pub exam_title: String,
    /// The exam's level.
    pub level: Level,
    /// The item's number in its section, from 1.
    pub number: i64,
    /// The item's section with this item only, as the student sees it.
    pub section: Section,
    /// The teacher's mark, once given.
    pub review: Option<Review>,
}

/// The section of item `item` with that item only, its exam's title and
/// level, and its number in the section.
async fn item_section(
    connection: &mut PgConnection,
    item: i64,
) -> Result<(Section, String, Level, i64), db::Error> {
    let row = sqlx::query!(
        r#"SELECT v.title AS exam_title, v.level, s.id, s.title, s.skill, s.reported_skill,
                  s.stimulus, i.content,
                  (SELECT count(*) FROM exam_items o
                   WHERE o.section_id = s.id AND o.position <= i.position) AS "number!"
           FROM exam_items i
           JOIN exam_sections s ON s.id = i.section_id
           JOIN exam_versions v ON v.id = s.version_id
           WHERE i.id = $1"#,
        item
    )
    .fetch_one(connection)
    .await?;
    let level: Level = from_text(&row.level)?;
    let skill = from_text(&row.skill)?;
    let stimulus: Stimulus = serde_json::from_value(row.stimulus)?;
    let mut content: Item = serde_json::from_value(row.content)?;
    content.for_level(level);
    let section = Section {
        id: row.id,
        title: row.title,
        skill,
        paper: paper_for(level, skill),
        reported_skill: row.reported_skill.as_deref().map(from_text).transpose()?,
        fixed_order: stimulus.fixes_item_order(),
        stimulus,
        items: vec![ExamItem {
            id: item,
            item: content,
        }],
    };
    Ok((section, row.exam_title, level, row.number))
}

/// A stored review: whether satisfied, the reason's code, the comment and
/// the approved texts.
fn review_from(
    satisfied: bool,
    reason: Option<&str>,
    comment: Option<String>,
    approved: Option<Value>,
) -> Result<Review, serde_json::Error> {
    Ok(Review {
        satisfied,
        reason: reason.map(from_text).transpose()?,
        comment,
        approved: approved.map(serde_json::from_value).transpose()?,
    })
}

/// The language of a stored code.
fn stored_language(code: &str) -> Result<FeedbackLanguage, db::Error> {
    Ok(FeedbackLanguage::parse(code).ok_or_else(|| format!("unknown language {code}"))?)
}

/// The length of a stored code.
fn stored_length(code: &str) -> Result<Length, db::Error> {
    Ok(Length::parse(code).ok_or_else(|| format!("unknown length {code}"))?)
}

/// The job's status as the page shows it.
fn ai_state(status: &str) -> AiState {
    match status {
        "pending" => AiState::Queued,
        "running" => AiState::Working,
        "done" => AiState::Done,
        _ => AiState::Failed,
    }
}

/// The drafts not marked yet, oldest first, or draft `job` alone, marked or
/// not. A failed draft leaves the queue once its item is drafted again; a
/// withdrawn one (`proposed::withdraw`) is never listed.
async fn read_drafts(
    connection: &mut PgConnection,
    job: Option<i64>,
) -> Result<Vec<Draft>, db::Error> {
    let rows = sqlx::query!(
        "SELECT e.job_id, e.item_id, e.exam_id, e.length, e.language, j.status, j.error,
                j.result, r.satisfied AS \"satisfied?\", r.reason, r.comment, r.approved,
                (SELECT c.model_id FROM ai_calls c
                 WHERE c.job_id = j.id AND c.outcome = 'done' LIMIT 1) AS model_id
         FROM explanation_jobs e
         JOIN ai_jobs j ON j.id = e.job_id
         LEFT JOIN explanation_reviews r ON r.job_id = e.job_id
         WHERE e.withdrawn_at IS NULL AND (($1::bigint IS NULL AND r.job_id IS NULL
                AND NOT (j.status = 'failed' AND EXISTS (
                    SELECT 1 FROM explanation_jobs n
                    WHERE n.exam_id = e.exam_id AND n.line = e.line AND n.job_id > e.job_id
                      AND n.withdrawn_at IS NULL)))
            OR e.job_id = $1)
         ORDER BY e.job_id",
        job
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut drafts = Vec::new();
    for row in rows {
        let language = stored_language(&row.language)?;
        let texts: Option<Texts> = row.result.map(serde_json::from_value).transpose()?;
        let review = row
            .satisfied
            .map(|satisfied| {
                review_from(satisfied, row.reason.as_deref(), row.comment, row.approved)
            })
            .transpose()?;
        let (section, exam_title, level, number) = item_section(connection, row.item_id).await?;
        drafts.push(Draft {
            job_id: row.job_id,
            ai: ai_state(&row.status),
            model_id: row.model_id,
            error: (row.status == "failed").then_some(row.error).flatten(),
            length: stored_length(&row.length)?,
            language,
            words: texts.as_ref().map(|texts| words(texts.get(language))),
            texts,
            exam_id: row.exam_id,
            exam_title,
            level,
            number,
            section,
            review,
        });
    }
    Ok(drafts)
}

/// Every marked draft, for the statistics.
async fn reviewed(connection: &mut PgConnection) -> Result<Vec<Reviewed>, db::Error> {
    let rows = sqlx::query!(
        "SELECT e.length, e.language, e.basis, j.result, r.satisfied, r.reason, r.approved
         FROM explanation_reviews r
         JOIN explanation_jobs e ON e.job_id = r.job_id
         JOIN ai_jobs j ON j.id = e.job_id"
    )
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|row| {
            let language = stored_language(&row.language)?;
            let basis: Basis = serde_json::from_value(row.basis)?;
            let draft: Option<Texts> = row.result.map(serde_json::from_value).transpose()?;
            let approved: Option<Texts> = row.approved.map(serde_json::from_value).transpose()?;
            Ok(Reviewed {
                length: stored_length(&row.length)?,
                item_type: basis.item_type,
                satisfied: row.satisfied,
                reason: row.reason.as_deref().map(from_text).transpose()?,
                draft_words: draft.map_or(0, |texts| words(texts.get(language))),
                approved_words: approved.map(|texts| words(texts.get(language))),
            })
        })
        .collect()
}

/// The drafts waiting for the teacher and the statistics of the marked
/// ones.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Explanations {
    /// The drafts not marked yet, oldest first.
    pub drafts: Vec<Draft>,
    /// What the marks so far show.
    pub stats: Stats,
}

/// The drafts and the statistics, read in one transaction.
async fn read_explanations(state: &AppState) -> Result<Explanations, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let drafts = read_drafts(&mut transaction, None).await?;
    let counted = stats(&reviewed(&mut transaction).await?);
    transaction.commit().await?;
    Ok(Explanations {
        drafts,
        stats: counted,
    })
}

/// The drafts of explanations waiting for the teacher's mark, and what the
/// marks so far show.
#[utoipa::path(
    get,
    path = "/api/explanations",
    tag = TAG,
    responses(
        (status = OK, description = "The drafts and the statistics", body = Explanations),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn list_explanations(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Explanations>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let explanations = read_explanations(&state)
        .await
        .map_err(|error| internal_error("read the explanations", &*error))?;
    Ok(Json(explanations))
}

/// How many drafts to ask for.
#[derive(Debug, Deserialize, ToSchema)]
struct DraftRequest {
    /// 1 to 50.
    count: usize,
}

/// Asks the AI for drafts on random published items it can explain
/// (Reading and Use of English without pictures), each at a length drawn
/// at random.
#[utoipa::path(
    post,
    path = "/api/explanations/drafts",
    tag = TAG,
    request_body = DraftRequest,
    responses(
        (status = OK, description = "Queued: the drafts and the statistics", body = Explanations),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = UNPROCESSABLE_ENTITY, description = "The count is not 1 to 50, or no item is left to explain"),
    ),
)]
async fn ask_drafts(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(request): Json<DraftRequest>,
) -> Result<Json<Explanations>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    if !(1..=MOST_DRAFTS).contains(&request.count) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let error = |error: db::Error| internal_error("queue explanations", &*error);
    let queue = async {
        let mut transaction = state.pool.begin().await?;
        let queued = queue_random(&mut transaction, request.count, teacher.id).await?;
        transaction.commit().await?;
        Ok::<_, db::Error>(queued)
    };
    let queued = queue.await.map_err(error)?;
    if queued == 0 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    tracing::info!(teacher = teacher.id, queued, "explanations asked of the AI");
    Ok(Json(read_explanations(&state).await.map_err(error)?))
}

/// The teacher's mark of a draft.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ExplanationMark {
    /// Satisfied: the AI's text is approved as it is, with nothing else.
    pub satisfied: bool,
    /// Why not; required when unsatisfied.
    pub reason: Option<Reason>,
    /// What is wrong; required when unsatisfied, 1 to 2000 characters.
    pub comment: Option<String>,
    /// The corrected texts to approve when unsatisfied; none leaves the
    /// draft unused.
    pub texts: Option<Texts>,
}

/// The review `request` makes of a draft the AI wrote as `draft`; `None`
/// when it does not fit: a satisfied mark with anything else, an
/// unsatisfied one without its reason and comment, or a text out of its
/// limits.
#[must_use]
pub fn review_of(request: &ExplanationMark, draft: &Texts) -> Option<Review> {
    if request.satisfied {
        let alone =
            request.reason.is_none() && request.comment.is_none() && request.texts.is_none();
        return alone.then(|| Review {
            satisfied: true,
            reason: None,
            comment: None,
            approved: Some(draft.clone()),
        });
    }
    let comment = request.comment.as_deref().map(str::trim)?;
    if comment.is_empty() || comment.chars().count() > super::prompt::TEXT_LIMIT {
        return None;
    }
    let approved = match &request.texts {
        Some(texts) => Some(texts.checked(None).ok()?),
        None => None,
    };
    Some(Review {
        satisfied: false,
        reason: Some(request.reason?),
        comment: Some(comment.to_owned()),
        approved,
    })
}

/// Stores the mark `request` of `teacher` on draft `job`, again when it was
/// marked before; the draft, or the status of the refusal. The draft's row
/// is held first, as a withdrawal holds it, so a draft withdrawn meanwhile
/// is not found.
async fn mark(
    connection: &mut PgConnection,
    job: i64,
    request: &ExplanationMark,
    teacher: i64,
) -> Result<Result<Draft, StatusCode>, db::Error> {
    sqlx::query!(
        "SELECT job_id FROM explanation_jobs WHERE job_id = $1 FOR UPDATE",
        job
    )
    .fetch_optional(&mut *connection)
    .await?;
    let Some(draft) = read_drafts(connection, Some(job)).await?.pop() else {
        return Ok(Err(StatusCode::NOT_FOUND));
    };
    let Some(texts) = draft.texts.as_ref().filter(|_| draft.ai == AiState::Done) else {
        return Ok(Err(StatusCode::UNPROCESSABLE_ENTITY));
    };
    let Some(review) = review_of(request, texts) else {
        return Ok(Err(StatusCode::UNPROCESSABLE_ENTITY));
    };
    sqlx::query!(
        "INSERT INTO explanation_reviews
             (job_id, satisfied, reason, comment, approved, teacher_id, reviewed_at)
         VALUES ($1, $2, $3, $4, $5, $6, now())
         ON CONFLICT (job_id) DO UPDATE
             SET satisfied = EXCLUDED.satisfied, reason = EXCLUDED.reason,
                 comment = EXCLUDED.comment, approved = EXCLUDED.approved,
                 teacher_id = EXCLUDED.teacher_id, reviewed_at = EXCLUDED.reviewed_at",
        job,
        review.satisfied,
        review.reason.map(Reason::as_str),
        review.comment,
        review
            .approved
            .as_ref()
            .map(serde_json::to_value)
            .transpose()?,
        teacher
    )
    .execute(&mut *connection)
    .await?;
    Ok(Ok(Draft {
        review: Some(review),
        ..draft
    }))
}

/// Marks a draft: satisfied approves the AI's text; unsatisfied needs a
/// reason and a comment, and approves the corrected texts when given. A
/// draft marked before is marked again.
#[utoipa::path(
    put,
    path = "/api/explanations/{job_id}/review",
    tag = TAG,
    params(("job_id" = i64, Path, description = "The draft's job")),
    request_body = ExplanationMark,
    responses(
        (status = OK, description = "Marked: the draft", body = Draft),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such draft"),
        (status = UNPROCESSABLE_ENTITY, description = "The AI has not written it, or the mark does not fit"),
    ),
)]
async fn review_draft(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(job): Path<i64>,
    Json(request): Json<ExplanationMark>,
) -> Result<Json<Draft>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let error = |error: db::Error| internal_error("mark an explanation", &*error);
    let change = async {
        let mut transaction = state.pool.begin().await?;
        let marked = mark(&mut transaction, job, &request, teacher.id).await?;
        if marked.is_ok() {
            transaction.commit().await?;
        }
        Ok::<_, db::Error>(marked)
    };
    let draft = change.await.map_err(error)??;
    tracing::info!(
        job,
        teacher = teacher.id,
        satisfied = request.satisfied,
        "explanation marked"
    );
    Ok(Json(draft))
}
