//! The key's proposals (step 5 of `docs/MCP.md`): wrong answers to a gap
//! that Claude Code proposed for the key (`propose_key_answer`), waiting
//! for the teacher on the test's results. A proposal never changes the key
//! by itself (domain rule 1): the teacher approves it, and only then
//! "add this answer to the key" ([`super::to_key`]) runs for a student of
//! the test who gave it, publishing the key and re-marking every student
//! with the same answer; or the teacher rejects it.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sqlx::{Acquire, PgConnection};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    change::Target,
    internal_error,
    to_key::{KeyRefusal, Outcome, add_in},
    work::Work,
};
use crate::{
    AppState,
    attempts::time::rfc3339,
    auth::{AuthSession, Role},
    db,
    exams::{Problem, item::Item},
    grading::normalize,
    login,
    results::feedback_prompt::{key_words, question},
};

/// The routes with their OpenAPI operations.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_key_proposals))
        .routes(routes!(approve_key_proposal))
        .routes(routes!(reject_key_proposal))
}

/// An answer proposed for the key, waiting for the teacher.
#[derive(Debug, Serialize, ToSchema)]
pub struct KeyProposal {
    /// The proposal's id.
    pub id: i64,
    /// The gap, as one of the students sat it.
    pub item_id: i64,
    /// The title of its section, such as "Listening Part 1".
    pub section: String,
    /// Its number in the section, from 1.
    pub number: u32,
    /// The question, shortened.
    pub question: String,
    /// The key's right answers, ` / ` between them.
    pub key: String,
    /// The answer proposed, as a student wrote it.
    pub answer: String,
    /// Why it should count, in Claude's words.
    pub reason: String,
    /// The model that proposed it.
    pub model_id: String,
    /// When, RFC 3339 in UTC.
    #[schema(format = DateTime)]
    pub proposed_at: String,
    /// How many students of the test gave this answer and the key marked
    /// it wrong.
    pub students: u32,
}

/// The proposal is approved: the answer is in the key and published.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProposalApproved {
    /// How many students of the test now have the answer counted.
    pub students: u32,
}

/// Why a proposal was not approved or rejected; nothing changed.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ProposalRefusal {
    /// The proposal was approved, rejected or withdrawn already.
    Decided,
    /// Every student who gave the answer is answering again.
    Answering,
    /// No student of the test has the answer marked wrong by the key now.
    Nobody,
    /// The key counts the answer already.
    NotApplicable,
    /// The question is no longer in the exam's draft.
    NotInDraft,
    /// The exam's draft has problems to fix in the editor first.
    DraftProblems {
        /// What to fix.
        problems: Vec<Problem>,
    },
}

impl From<KeyRefusal> for ProposalRefusal {
    fn from(refusal: KeyRefusal) -> Self {
        match refusal {
            KeyRefusal::NotApplicable => Self::NotApplicable,
            KeyRefusal::NotInDraft => Self::NotInDraft,
            KeyRefusal::DraftProblems { problems } => Self::DraftProblems { problems },
        }
    }
}

/// A gap answer of a work that the key marked wrong and no teacher marked.
#[derive(Debug, Clone)]
pub struct WrongGap {
    /// The item.
    pub item_id: i64,
    /// The answer as saved, trimmed.
    pub answer: String,
}

/// The gap answers of `work` that the key gave less than every mark and
/// that no teacher marked by hand: the answers a key check reads.
#[must_use]
pub fn wrong_gaps(work: &Work) -> Vec<WrongGap> {
    let gaps: HashMap<i64, bool> = (work.sections.iter())
        .flat_map(|section| &section.items)
        .map(|item| (item.id, matches!(item.item, Item::GapFill { .. })))
        .collect();
    let answers: HashMap<i64, &str> = (work.answers.iter())
        .map(|answer| (answer.item_id, answer.answer.trim()))
        .collect();
    (work.marks.iter())
        .filter(|mark| !mark.by_teacher && mark.by_key.is_some_and(|marks| marks < mark.max))
        .filter(|mark| gaps.get(&mark.item_id).copied().unwrap_or(false))
        .filter_map(|mark| {
            let answer = answers
                .get(&mark.item_id)
                .filter(|answer| !answer.is_empty())?;
            Some(WrongGap {
                item_id: mark.item_id,
                answer: (*answer).to_owned(),
            })
        })
        .collect()
}

/// A proposal as stored.
#[derive(Debug, Clone)]
pub struct Stored {
    /// Its id.
    pub id: i64,
    /// The gap named.
    pub item_id: i64,
    /// The gap's line across versions.
    pub line: i64,
    /// The answer.
    pub answer: String,
    /// The answer normalised.
    pub normalized: String,
    /// Why.
    pub reason: String,
    /// `waiting`, `approved`, `rejected` or `withdrawn`.
    pub status: String,
    /// The model.
    pub model_id: String,
    /// When proposed, ms since the epoch.
    pub at_ms: i64,
    /// When decided, ms since the epoch.
    pub decided_ms: Option<i64>,
}

/// Every proposal of test `test`, oldest first.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn proposals_of(
    connection: &mut PgConnection,
    test: i64,
) -> Result<Vec<Stored>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT p.id, p.item_id, p.line, p.answer, p.normalized, p.reason, p.status,
                  c.model_id, (extract(epoch FROM c.at) * 1000)::bigint AS "at_ms!",
                  (extract(epoch FROM p.decided_at) * 1000)::bigint AS decided_ms
           FROM key_proposals p JOIN key_checks c ON c.id = p.check_id
           WHERE p.assignment_id = $1 ORDER BY p.id"#,
        test
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| Stored {
            id: row.id,
            item_id: row.item_id,
            line: row.line,
            answer: row.answer,
            normalized: row.normalized,
            reason: row.reason,
            status: row.status,
            model_id: row.model_id,
            at_ms: row.at_ms,
            decided_ms: row.decided_ms,
        })
        .collect())
}

/// The line of each item of `items` (`exam_items.lineage`, or its own id).
///
/// # Errors
///
/// Fails when the database fails.
pub async fn lines_of(
    connection: &mut PgConnection,
    items: &[i64],
) -> Result<HashMap<i64, i64>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT id, COALESCE(lineage, id) AS "line!" FROM exam_items WHERE id = ANY($1)"#,
        items
    )
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.line)).collect())
}

/// An answer of a test's student to a gap's line that the key marked wrong.
#[derive(Debug, Clone)]
pub struct GivenWrong {
    /// The student.
    pub student_id: i64,
    /// The item as the student sat it.
    pub item_id: i64,
}

/// The students of test `test` whose answer to the gap of line `line` is
/// `normalized` and that the key marked wrong, by attempt.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn given_wrong(
    connection: &mut PgConnection,
    test: i64,
    line: i64,
    normalized: &str,
) -> Result<Vec<GivenWrong>, sqlx::Error> {
    let rows = sqlx::query!(
        "SELECT t.student_id, a.item_id, a.answer FROM attempt_answers a
         JOIN exam_attempts t ON t.id = a.attempt_id
         JOIN exam_items i ON i.id = a.item_id
         JOIN attempt_marks m ON m.attempt_id = a.attempt_id AND m.item_id = a.item_id
         WHERE t.assignment_id = $1 AND t.replaced_at IS NULL
           AND COALESCE(i.lineage, i.id) = $2 AND m.by_key < m.max_marks
         ORDER BY t.id",
        test,
        line
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .filter(|row| normalize(&row.answer) == normalized)
        .map(|row| GivenWrong {
            student_id: row.student_id,
            item_id: row.item_id,
        })
        .collect())
}

/// The proposals of test `id` waiting for the teacher.
#[utoipa::path(
    get,
    path = "/api/assignments/{id}/key-proposals",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    responses(
        (status = OK, description = "The waiting proposals, oldest first", body = [KeyProposal]),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn list_key_proposals(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<KeyProposal>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let read = async {
        let mut connection = state.pool.acquire().await?;
        waiting(&mut connection, id).await
    };
    let proposals = read
        .await
        .map_err(|error: db::Error| internal_error("list the key's proposals", &*error))?;
    Ok(Json(proposals))
}

/// The waiting proposals of test `test` as the teacher's list shows them.
async fn waiting(connection: &mut PgConnection, test: i64) -> Result<Vec<KeyProposal>, db::Error> {
    let stored = proposals_of(connection, test).await?;
    let mut proposals = Vec::new();
    for proposal in stored.into_iter().filter(|each| each.status == "waiting") {
        let place = sqlx::query!(
            "SELECT s.title, i.position, i.content FROM exam_items i
             JOIN exam_sections s ON s.id = i.section_id WHERE i.id = $1",
            proposal.item_id
        )
        .fetch_one(&mut *connection)
        .await?;
        let item: Item = serde_json::from_value(place.content)?;
        let given = given_wrong(connection, test, proposal.line, &proposal.normalized).await?;
        proposals.push(KeyProposal {
            id: proposal.id,
            item_id: proposal.item_id,
            section: place.title,
            number: u32::try_from(place.position).unwrap_or_default() + 1,
            question: question(&item),
            key: key_words(&item),
            answer: proposal.answer,
            reason: proposal.reason,
            model_id: proposal.model_id,
            proposed_at: rfc3339(proposal.at_ms),
            students: u32::try_from(given.len()).unwrap_or(u32::MAX),
        });
    }
    Ok(proposals)
}

/// Approves a proposal: its answer goes into the key as "Add this answer
/// to the key" puts it, for a student of the test who gave it.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/key-proposals/{proposal_id}/approve",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("proposal_id" = i64, Path, description = "The proposal's id"),
    ),
    responses(
        (status = OK, description = "In the key and published", body = ProposalApproved),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such proposal of the test"),
        (status = UNPROCESSABLE_ENTITY, description = "Not approved, and why", body = ProposalRefusal),
    ),
)]
async fn approve_key_proposal(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, proposal_id)): Path<(i64, i64)>,
) -> Result<Json<ProposalApproved>, Response> {
    let teacher = login::require(&auth, Role::Teacher)
        .await
        .map_err(IntoResponse::into_response)?;
    let failed = |error: &dyn std::fmt::Display| {
        internal_error("approve a key proposal", error).into_response()
    };
    let decided = async {
        let mut transaction = state.pool.begin().await?;
        let decision = approve(&mut transaction, (id, proposal_id), teacher.id).await?;
        if matches!(decision, Decision::Done(_)) {
            transaction.commit().await?;
        }
        Ok::<_, db::Error>(decision)
    };
    match decided.await.map_err(|error| failed(&*error))? {
        Decision::Done(students) => {
            tracing::info!(
                assignment = id,
                proposal = proposal_id,
                teacher = teacher.id,
                students,
                "key proposal approved"
            );
            Ok(Json(ProposalApproved { students }))
        }
        Decision::NotFound => Err(StatusCode::NOT_FOUND.into_response()),
        Decision::Refused(refusal) => {
            Err((StatusCode::UNPROCESSABLE_ENTITY, Json(refusal)).into_response())
        }
    }
}

/// What a teacher's decision came to.
enum Decision {
    /// Made: for an approval, how many students now count the answer.
    Done(u32),
    /// No such proposal of the test.
    NotFound,
    /// Refused, and why.
    Refused(ProposalRefusal),
}

/// Approves proposal `proposal` of test `test` (the pair) in the caller's
/// transaction: each student who gave the answer is tried in turn, each
/// in a savepoint, until the key takes it.
async fn approve(
    transaction: &mut PgConnection,
    (test, proposal): (i64, i64),
    teacher: i64,
) -> Result<Decision, db::Error> {
    let Some((line, normalized)) = locked_waiting(transaction, test, proposal).await? else {
        return Ok(Decision::NotFound);
    };
    let Some((line, normalized)) = line.zip(normalized) else {
        return Ok(Decision::Refused(ProposalRefusal::Decided));
    };
    let mut answering = false;
    for given in given_wrong(transaction, test, line, &normalized).await? {
        let target = Target {
            id: test,
            student_id: given.student_id,
            item_id: given.item_id,
            teacher,
        };
        let mut savepoint = (&mut *transaction).begin().await?;
        match add_in(&mut savepoint, target).await? {
            Outcome::Added(_, others) => {
                savepoint.commit().await?;
                decide(transaction, proposal, "approved", teacher).await?;
                return Ok(Decision::Done(others.saturating_add(1)));
            }
            Outcome::NotMarked => answering = true,
            Outcome::NotFound => {}
            Outcome::Refused(refusal) => return Ok(Decision::Refused(refusal.into())),
        }
    }
    let refusal = if answering {
        ProposalRefusal::Answering
    } else {
        ProposalRefusal::Nobody
    };
    Ok(Decision::Refused(refusal))
}

/// Locks proposal `proposal` of test `test`; `None` when there is no such
/// proposal, else its line and normalised answer, both `None` when it is
/// no longer waiting.
async fn locked_waiting(
    connection: &mut PgConnection,
    test: i64,
    proposal: i64,
) -> Result<Option<(Option<i64>, Option<String>)>, sqlx::Error> {
    let row = sqlx::query!(
        "SELECT line, normalized, status FROM key_proposals
         WHERE id = $1 AND assignment_id = $2 FOR UPDATE",
        proposal,
        test
    )
    .fetch_optional(connection)
    .await?;
    Ok(row.map(|row| {
        let waiting = row.status == "waiting";
        (
            waiting.then_some(row.line),
            waiting.then_some(row.normalized),
        )
    }))
}

/// Records the teacher's `status` of a waiting proposal.
async fn decide(
    connection: &mut PgConnection,
    proposal: i64,
    status: &str,
    teacher: i64,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query!(
        "UPDATE key_proposals SET status = $2, decided_by = $3, decided_at = now()
         WHERE id = $1 AND status = 'waiting'",
        proposal,
        status,
        teacher
    )
    .execute(connection)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Rejects a proposal: the key stays as it is.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/key-proposals/{proposal_id}/reject",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("proposal_id" = i64, Path, description = "The proposal's id"),
    ),
    responses(
        (status = NO_CONTENT, description = "Rejected"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such proposal of the test"),
        (status = UNPROCESSABLE_ENTITY, description = "Decided already", body = ProposalRefusal),
    ),
)]
async fn reject_key_proposal(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, proposal_id)): Path<(i64, i64)>,
) -> Result<StatusCode, Response> {
    let teacher = login::require(&auth, Role::Teacher)
        .await
        .map_err(IntoResponse::into_response)?;
    let decided = async {
        let mut transaction = state.pool.begin().await?;
        let found = locked_waiting(&mut transaction, id, proposal_id).await?;
        let decision = match found {
            None => Decision::NotFound,
            Some((None, _) | (_, None)) => Decision::Refused(ProposalRefusal::Decided),
            Some(_) => {
                decide(&mut transaction, proposal_id, "rejected", teacher.id).await?;
                Decision::Done(0)
            }
        };
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(decision)
    };
    let decision = decided
        .await
        .map_err(|error| internal_error("reject a key proposal", &error).into_response())?;
    match decision {
        Decision::Done(_) => {
            tracing::info!(
                assignment = id,
                proposal = proposal_id,
                teacher = teacher.id,
                "key proposal rejected"
            );
            Ok(StatusCode::NO_CONTENT)
        }
        Decision::NotFound => Err(StatusCode::NOT_FOUND.into_response()),
        Decision::Refused(refusal) => {
            Err((StatusCode::UNPROCESSABLE_ENTITY, Json(refusal)).into_response())
        }
    }
}
