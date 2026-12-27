//! "Add this answer to the key" (step 3.3c2): a student's answer to a gap
//! that the key marked wrong becomes a right answer of the exam. The
//! question's copy in the exam's draft (made when there is none) gets it,
//! and the draft is published at once: the teacher's click is the approval
//! (owner, 2026-12-22). The answer counts for this student and for every
//! student of the test who gave the same one, by a mark set by hand: their
//! attempts stay on the version they sat. `docs/DECISIONS.md`, "Grading".

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    change::{HandMark, Target, set_override},
    internal_error, job,
    work::{Work, attempt_of, marked_stop, read_work},
};
use crate::{
    AppState,
    attempts::ledger::locked_time,
    auth::{AuthSession, Role},
    db,
    exams::{
        Problem,
        content::{Level, from_text},
        item::Item,
        locked_draft, publish_draft,
    },
    grading::{grade, normalize},
    login,
};

/// The route with its OpenAPI operation.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(add_to_key))
}

/// The answer is in the key.
#[derive(Serialize, ToSchema)]
pub struct KeyAdded {
    /// The student's work, marked again.
    pub work: Work,
    /// How many other students of the test gave the same answer and now
    /// have it counted.
    pub others: u32,
}

/// Why the answer did not go into the key; nothing changed.
#[derive(Serialize, ToSchema)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum KeyRefusal {
    /// Not a gap, no answer, or the key gives it every mark already.
    NotApplicable,
    /// The question is not in the exam's draft: deleted, no longer a gap,
    /// or in a draft started before this step.
    NotInDraft,
    /// The draft has problems to fix in the editor before it is published.
    DraftProblems {
        /// What to fix.
        problems: Vec<Problem>,
    },
}

/// What adding the answer came to.
pub(super) enum Outcome {
    /// Added: the attempt, and how many others now count the answer.
    Added(i64, u32),
    /// No such started student or item of the papers sat.
    NotFound,
    /// The student answers again, or the marks are coming.
    NotMarked,
    /// Refused, and why.
    Refused(KeyRefusal),
}

/// Adds the answer of a student to a gap to the exam's key and publishes
/// it, then counts the answer for every student of the test who gave it.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/students/{student_id}/marks/{item_id}/key",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
        ("item_id" = i64, Path, description = "Item id"),
    ),
    responses(
        (status = OK, description = "In the key and published; the work marked again", body = KeyAdded),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "Not started, or not an item of the papers sat"),
        (status = CONFLICT, description = "Not marked: the student answers"),
        (status = UNPROCESSABLE_ENTITY, description = "Not added, and why", body = KeyRefusal),
    ),
)]
async fn add_to_key(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id, item_id)): Path<(i64, i64, i64)>,
) -> Result<Json<KeyAdded>, Response> {
    let teacher = login::require(&auth, Role::Teacher)
        .await
        .map_err(IntoResponse::into_response)?;
    let target = Target {
        id,
        student_id,
        item_id,
        teacher: teacher.id,
    };
    let failed = |error: &dyn std::fmt::Display| {
        internal_error("add an answer to the key", error).into_response()
    };
    let outcome = add(&state, target).await.map_err(|error| failed(&*error))?;
    let (attempt, others) = match outcome {
        Outcome::Added(attempt, others) => (attempt, others),
        Outcome::NotFound => return Err(StatusCode::NOT_FOUND.into_response()),
        Outcome::NotMarked => return Err(StatusCode::CONFLICT.into_response()),
        Outcome::Refused(refusal) => {
            return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(refusal)).into_response());
        }
    };
    tracing::info!(
        assignment = id,
        student = student_id,
        item = item_id,
        teacher = teacher.id,
        others,
        "answer added to the key"
    );
    let mut connection = state.pool.acquire().await.map_err(|error| failed(&error))?;
    let work = read_work(&mut connection, attempt)
        .await
        .map_err(|error| failed(&*error))?
        .ok_or_else(|| StatusCode::NOT_FOUND.into_response())?;
    Ok(Json(KeyAdded { work, others }))
}

/// Adds the answer in one transaction ([`add_in`]).
async fn add(state: &AppState, target: Target) -> Result<Outcome, db::Error> {
    let mut transaction = state.pool.begin().await?;
    let outcome = add_in(&mut transaction, target).await?;
    if matches!(outcome, Outcome::Added(..)) {
        transaction.commit().await?;
    }
    Ok(outcome)
}

/// Adds the answer of `target` in the caller's transaction, which commits
/// only when it comes back [`Outcome::Added`]: the exam and its draft
/// locked first, then the attempts, so two teachers adding answers take
/// turns. The key's proposals approve through it too (`proposals`).
pub(super) async fn add_in(
    transaction: &mut PgConnection,
    target: Target,
) -> Result<Outcome, db::Error> {
    let Some(attempt) = attempt_of(transaction, target.id, target.student_id).await? else {
        return Ok(Outcome::NotFound);
    };
    let Some(exam) = exam_of(transaction, target.item_id).await? else {
        return Ok(Outcome::NotFound);
    };
    let Some((draft, fresh)) = locked_draft(transaction, exam).await? else {
        return Ok(Outcome::NotFound);
    };
    let Some((time, _)) = locked_time(transaction, attempt, true).await? else {
        return Ok(Outcome::NotFound);
    };
    let Some((stopped_ms, graded_ms)) = marked_stop(transaction, attempt, time).await? else {
        return Ok(Outcome::NotMarked);
    };
    let Some(asked) = asked(transaction, attempt, target.item_id).await? else {
        return Ok(Outcome::NotFound);
    };
    let Some(answer) = asked.wrong_gap_answer() else {
        return Ok(Outcome::Refused(KeyRefusal::NotApplicable));
    };
    let added = match put_in_draft(transaction, draft, asked.lineage, answer).await? {
        Ok(added) => added,
        Err(refusal) => return Ok(Outcome::Refused(refusal)),
    };
    if added || !fresh {
        let published = publish_draft(transaction, exam, draft, target.teacher).await?;
        if let Err(problems) = published {
            return Ok(Outcome::Refused(KeyRefusal::DraftProblems { problems }));
        }
    } else {
        // The published version has the answer already: no new version.
        sqlx::query!("DELETE FROM exam_versions WHERE id = $1", draft)
            .execute(&mut *transaction)
            .await?;
    }
    let mark = HandMark {
        attempt,
        item: target.item_id,
        awarded: asked.max,
        teacher: target.teacher,
    };
    set_override(transaction, mark).await?;
    job::mark(transaction, attempt, stopped_ms, Some(graded_ms)).await?;
    let others = count_for_others(transaction, target, attempt, &asked).await?;
    Ok(Outcome::Added(attempt, others))
}

/// The exam that item `item` belongs to.
async fn exam_of(connection: &mut PgConnection, item: i64) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT v.exam_id FROM exam_items i
         JOIN exam_sections s ON s.id = i.section_id
         JOIN exam_versions v ON v.id = s.version_id
         WHERE i.id = $1",
        item
    )
    .fetch_optional(connection)
    .await
}

/// An item of an attempt with its answer and marks.
struct Asked {
    /// The item as the student sat it.
    item: Item,
    /// The first item of its line ([`put_in_draft`]).
    lineage: i64,
    /// The student's answer.
    answer: String,
    /// Marks of a fully right answer.
    max: f64,
    /// Marks the key gave; `None` when a person marks it.
    by_key: Option<f64>,
}

impl Asked {
    /// The answer, when it is one to a gap that the key gives less than
    /// every mark.
    fn wrong_gap_answer(&self) -> Option<&str> {
        let wrong = self.by_key.is_some_and(|marks| marks < self.max);
        let answer = self.answer.trim();
        (matches!(self.item, Item::GapFill { .. }) && wrong && !answer.is_empty()).then_some(answer)
    }
}

/// Item `item` of `attempt` with its answer and marks; `None` when it is
/// not an item of the papers sat.
async fn asked(
    connection: &mut PgConnection,
    attempt: i64,
    item: i64,
) -> Result<Option<Asked>, db::Error> {
    let row = sqlx::query!(
        r#"SELECT i.content, COALESCE(i.lineage, i.id) AS "lineage!", m.max_marks, m.by_key,
                  COALESCE(a.answer, '') AS "answer!"
           FROM attempt_marks m
           JOIN exam_items i ON i.id = m.item_id
           LEFT JOIN attempt_answers a ON a.attempt_id = m.attempt_id AND a.item_id = m.item_id
           WHERE m.attempt_id = $1 AND m.item_id = $2"#,
        attempt,
        item
    )
    .fetch_optional(connection)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    Ok(Some(Asked {
        item: serde_json::from_value(row.content)?,
        lineage: row.lineage,
        answer: row.answer,
        max: row.max_marks,
        by_key: row.by_key,
    }))
}

/// Puts `answer` among the right answers of the draft's copy of the item
/// of line `lineage` (`exam_items.lineage`); whether the key changed: not
/// when it gives the answer every mark already.
async fn put_in_draft(
    connection: &mut PgConnection,
    draft: i64,
    lineage: i64,
    answer: &str,
) -> Result<Result<bool, KeyRefusal>, db::Error> {
    let Some(row) = sqlx::query!(
        "SELECT i.id, i.content, v.level FROM exam_items i
         JOIN exam_sections s ON s.id = i.section_id
         JOIN exam_versions v ON v.id = s.version_id
         WHERE s.version_id = $1 AND COALESCE(i.lineage, i.id) = $2",
        draft,
        lineage
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(Err(KeyRefusal::NotInDraft));
    };
    let level: Level = from_text(&row.level)?;
    let marks = |content: &Value| -> Result<Option<bool>, serde_json::Error> {
        let item: Item = serde_json::from_value(content.clone())?;
        let gap = matches!(item, Item::GapFill { .. });
        Ok(gap.then(|| grade(&item, answer, level).is_some_and(|mark| mark.is_full())))
    };
    match marks(&row.content)? {
        None => return Ok(Err(KeyRefusal::NotInDraft)),
        Some(true) => return Ok(Ok(false)),
        Some(false) => {}
    }
    let content = with_answer(&row.content, answer);
    // A right answer written in the key is right whatever the other rules
    // say (`grading::gap`); anything else is a fault of this function.
    if marks(&content)? != Some(true) {
        return Err("the key with the answer added does not give every mark".into());
    }
    sqlx::query!(
        "UPDATE exam_items SET content = $2 WHERE id = $1",
        row.id,
        content
    )
    .execute(connection)
    .await?;
    Ok(Ok(true))
}

/// A gap's stored `content` with `answer` among its right answers (its
/// spaces tidied), and no longer among the rejected or partial ones. The
/// fields the server does not know stay.
fn with_answer(content: &Value, answer: &str) -> Value {
    let text = answer.split_whitespace().collect::<Vec<_>>().join(" ");
    let same = normalize(&text);
    let mut content = content.clone();
    if let Some(fields) = content.as_object_mut() {
        for list in ["rejected", "partial"] {
            if let Some(Value::Array(entries)) = fields.get_mut(list) {
                entries.retain(|entry| entry.as_str().is_none_or(|entry| normalize(entry) != same));
            }
        }
        let accepted = fields
            .entry("accepted")
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(entries) = accepted {
            entries.push(Value::String(text));
        }
    }
    content
}

/// Sets every mark for the other students of the test who gave the same
/// answer (case and spaces aside) to the item's line, where the key gave
/// less and the teacher set nothing; how many. An attempt the student
/// answers again is left alone.
async fn count_for_others(
    connection: &mut PgConnection,
    target: Target,
    attempt: i64,
    asked: &Asked,
) -> Result<u32, db::Error> {
    let answers = sqlx::query!(
        "SELECT a.attempt_id, a.item_id, a.answer FROM attempt_answers a
         JOIN exam_attempts t ON t.id = a.attempt_id
         JOIN exam_items i ON i.id = a.item_id
         WHERE t.assignment_id = $1 AND t.id <> $2 AND t.replaced_at IS NULL
           AND COALESCE(i.lineage, i.id) = $3
         ORDER BY a.attempt_id",
        target.id,
        attempt,
        asked.lineage
    )
    .fetch_all(&mut *connection)
    .await?;
    let same = normalize(&asked.answer);
    let mut others = 0;
    for answer in answers
        .iter()
        .filter(|answer| normalize(&answer.answer) == same)
    {
        let mark = HandMark {
            attempt: answer.attempt_id,
            item: answer.item_id,
            awarded: asked.max,
            teacher: target.teacher,
        };
        if count_for(connection, mark).await? {
            others += 1;
        }
    }
    Ok(others)
}

/// Sets `mark` when its attempt is marked, the key gave less and the
/// teacher set nothing, then marks the attempt again; whether it did.
async fn count_for(connection: &mut PgConnection, mark: HandMark) -> Result<bool, db::Error> {
    let Some((time, _)) = locked_time(connection, mark.attempt, true).await? else {
        return Ok(false);
    };
    let Some((stopped_ms, graded_ms)) = marked_stop(connection, mark.attempt, time).await? else {
        return Ok(false);
    };
    let wrong = sqlx::query_scalar!(
        r#"SELECT m.by_key < m.max_marks AS "wrong!" FROM attempt_marks m
           WHERE m.attempt_id = $1 AND m.item_id = $2 AND m.by_key IS NOT NULL
             AND NOT EXISTS (SELECT 1 FROM mark_overrides o
                             WHERE o.attempt_id = m.attempt_id AND o.item_id = m.item_id)"#,
        mark.attempt,
        mark.item
    )
    .fetch_optional(&mut *connection)
    .await?;
    if wrong != Some(true) {
        return Ok(false);
    }
    set_override(connection, mark).await?;
    job::mark(connection, mark.attempt, stopped_ms, Some(graded_ms)).await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::with_answer;
    use serde_json::json;

    #[test]
    fn the_answer_joins_the_right_ones_and_leaves_the_wrong_ones() {
        let gap = json!({
            "item_type": "gap_fill", "prompt": "On ___.", "accepted": ["Tuesday"],
            "rejected": ["TUES", "Tue"], "partial": [" tues "], "spelling": "strict"
        });
        let added = with_answer(&gap, "  tues  ");
        assert_eq!(added["accepted"], json!(["Tuesday", "tues"]));
        assert_eq!(added["rejected"], json!(["Tue"]));
        assert_eq!(added["partial"], json!([]));
        assert_eq!(added["spelling"], "strict", "unknown fields stay");
    }

    #[test]
    fn a_gap_without_a_list_of_right_answers_gets_one() {
        let added = with_answer(&json!({ "item_type": "gap_fill" }), "a  lot");
        assert_eq!(added["accepted"], json!(["a lot"]));
    }
}
