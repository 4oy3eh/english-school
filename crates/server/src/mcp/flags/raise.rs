//! `flag_student`: one review of a part or of the whole attempt, its signs
//! stored as flags, in one transaction with its journal entry.

use std::collections::HashSet;

use rmcp::Json;
use serde_json::json;
use sqlx::PgConnection;

use super::{FlagAnswer, FlagParams, MAX_EVIDENCE, MAX_SIGNS, RaisedFlag, SignInput};
use crate::{
    AppState,
    ai::jobs::MAX_MODEL_ID,
    attempts::{
        ledger::{Attempts, times},
        time::Time,
    },
    exams::content::to_text,
    integrity::reviews::current_flags,
    mcp::{
        changes::{
            Named,
            journal::{self, Entry},
            outcome::{Outcome, checked_name, server},
        },
        shared::{ToolResult, app_address, work_link},
    },
    results::work::attempt_of,
};

/// Stores the review of `params` and commits it with its journal entry.
///
/// # Errors
///
/// The message for the model: a wrong name, a part outside the test, an
/// attempt not started, or the server's failure. Nothing was stored then.
pub async fn run(state: &AppState, params: FlagParams) -> ToolResult<FlagAnswer> {
    checked(&params)?;
    let mut transaction = (state.pool.begin().await).map_err(server("start a review"))?;
    let (name, attempt) = attempt_named(&mut transaction, &params).await?;
    let parts = part_titles(&mut transaction, attempt, &params).await?;
    let during_test = running(&mut transaction, attempt).await?;
    let replaced = replaced(&mut transaction, attempt, params.part).await?;
    let (review, flags) = store(&mut transaction, attempt, during_test, &params, &parts).await?;
    let link = work_link(&app_address(state), params.test, params.student);
    let flag_ids: Vec<i64> = flags.iter().map(|flag| flag.flag_id).collect();
    let part = params.part.and_then(|id| parts.get(id));
    let what = format!(
        "{name}: review of {}, {} sign(s)",
        part.as_deref().unwrap_or("the whole attempt"),
        flags.len()
    );
    let outcome = Outcome::new(
        what,
        Some(link.clone()),
        json!({ "replaced": replaced }),
        json!({ "review": review, "flags": flag_ids }),
    );
    let change_id = journalled(&mut transaction, &params, &outcome).await?;
    transaction
        .commit()
        .await
        .map_err(server("commit a review"))?;
    tracing::info!(review, attempt, signs = flags.len(), model = %params.model_id, "MCP review stored");
    Ok(Json(FlagAnswer {
        review_id: review,
        change_id,
        student: name,
        part,
        during_test,
        flags,
        replaced: replaced.len(),
        link,
    }))
}

/// The name of the student of `params`, checked against `expect_name`, and
/// their attempt at the test.
async fn attempt_named(
    connection: &mut PgConnection,
    params: &FlagParams,
) -> Result<(String, i64), String> {
    let who = Named {
        student: params.student,
        expect_name: params.expect_name.clone(),
    };
    let name = checked_name(connection, &who).await?;
    let attempt = (attempt_of(connection, params.test, params.student).await)
        .map_err(server("read an attempt"))?
        .ok_or_else(|| {
            format!(
                "{name} has not started test {}: nothing to review",
                params.test
            )
        })?;
    Ok((name, attempt))
}

/// Stores the review of `params` on `attempt` and its flags; the review's
/// id and the flags raised.
async fn store(
    connection: &mut PgConnection,
    attempt: i64,
    during_test: bool,
    params: &FlagParams,
    parts: &Titles,
) -> Result<(i64, Vec<RaisedFlag>), String> {
    let review = sqlx::query_scalar!(
        "INSERT INTO integrity_reviews (attempt_id, section_id, during_test, model_id)
         VALUES ($1, $2, $3, $4) RETURNING id",
        attempt,
        params.part,
        during_test,
        params.model_id.trim()
    )
    .fetch_one(&mut *connection)
    .await
    .map_err(server("store a review"))?;
    let mut flags = Vec::with_capacity(params.signs.len());
    for sign in &params.signs {
        let section = sign.part.or(params.part);
        let flag_id = insert_flag(connection, review, section, sign).await?;
        flags.push(RaisedFlag {
            flag_id,
            sign: sign.sign,
            confidence: sign.confidence,
            part: section.and_then(|id| parts.get(id)),
        });
    }
    Ok((review, flags))
}

/// Refuses a missing model id, too many signs, an empty or long evidence,
/// a sign's own part in a review of one part, or a sign twice.
fn checked(params: &FlagParams) -> Result<(), String> {
    let model = params.model_id.trim();
    if model.is_empty() || model.chars().count() > MAX_MODEL_ID {
        return Err(format!(
            "`model_id` must be your model id, 1 to {MAX_MODEL_ID} characters"
        ));
    }
    if params.signs.len() > MAX_SIGNS {
        return Err(format!("a review has at most {MAX_SIGNS} signs"));
    }
    let mut seen = HashSet::new();
    for (position, sign) in params.signs.iter().enumerate() {
        let evidence = sign.evidence.trim();
        if evidence.is_empty() || evidence.chars().count() > MAX_EVIDENCE {
            return Err(format!(
                "sign {position}: `evidence` must say what was seen, in 1 to {MAX_EVIDENCE} characters"
            ));
        }
        if params.part.is_some() && sign.part.is_some() {
            return Err(format!(
                "sign {position}: leave its `part` out in a review of one part"
            ));
        }
        if !seen.insert((sign.part, sign.sign)) {
            return Err(format!(
                "sign {position}: the same sign twice in one part; put the evidence in one"
            ));
        }
    }
    Ok(())
}

/// The titles of the parts `params` names, by section id, after checking
/// each is a part of the attempt's exam.
async fn part_titles(
    connection: &mut PgConnection,
    attempt: i64,
    params: &FlagParams,
) -> Result<Titles, String> {
    let wanted: Vec<i64> = (params.part.into_iter())
        .chain(params.signs.iter().filter_map(|sign| sign.part))
        .collect();
    let rows = sqlx::query!(
        "SELECT s.id, s.title FROM exam_sections s
         JOIN exam_attempts a ON a.version_id = s.version_id
         WHERE a.id = $1 AND s.id = ANY($2)",
        attempt,
        &wanted
    )
    .fetch_all(connection)
    .await
    .map_err(server("read the parts"))?;
    let titles = Titles(rows.into_iter().map(|row| (row.id, row.title)).collect());
    match wanted.iter().find(|id| titles.get(**id).is_none()) {
        Some(id) => Err(format!(
            "part {id} is not a part of this test: `student_work` gives each question's `part_id`"
        )),
        None => Ok(titles),
    }
}

/// Part titles by section id.
struct Titles(Vec<(i64, String)>);

impl Titles {
    /// The title of part `id`.
    fn get(&self, id: i64) -> Option<String> {
        (self.0.iter())
            .find(|(section, _)| *section == id)
            .map(|(_, title)| title.clone())
    }
}

/// Whether the attempt's time still runs.
async fn running(connection: &mut PgConnection, attempt: i64) -> Result<bool, String> {
    let (times, _) = (times(connection, Attempts::One(attempt)).await)
        .map_err(server("read the attempt's time"))?;
    Ok(matches!(times.get(&attempt), Some(Time::Running { .. })))
}

/// The current flags of `attempt` a review of `part` (none: the whole
/// attempt) replaces.
async fn replaced(
    connection: &mut PgConnection,
    attempt: i64,
    part: Option<i64>,
) -> Result<Vec<i64>, String> {
    let current = (current_flags(connection, Some(attempt), None).await)
        .map_err(|error| crate::mcp::shared::failed("read the current flags", &*error))?;
    Ok((current.get(&attempt).into_iter().flatten())
        .filter(|flag| part.is_none() || flag.section_id == part)
        .map(|flag| flag.id)
        .collect())
}

/// Stores `sign` of `review` in part `section`; the flag's id.
async fn insert_flag(
    connection: &mut PgConnection,
    review: i64,
    section: Option<i64>,
    sign: &SignInput,
) -> Result<i64, String> {
    let name = to_text(&sign.sign).map_err(server("name a sign"))?;
    let confidence = to_text(&sign.confidence).map_err(server("name a confidence"))?;
    sqlx::query_scalar!(
        "INSERT INTO review_flags (review_id, section_id, sign, confidence, evidence)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
        review,
        section,
        name,
        confidence,
        sign.evidence.trim()
    )
    .fetch_one(connection)
    .await
    .map_err(server("store a flag"))
}

/// Journals the review as a batch of one change; the change's id.
async fn journalled(
    connection: &mut PgConnection,
    params: &FlagParams,
    outcome: &Outcome,
) -> Result<i64, String> {
    let batch = journal::new_batch(connection, params.model_id.trim())
        .await
        .map_err(server("journal a review"))?;
    let input = serde_json::to_value(params).map_err(server("journal a review"))?;
    let entry = Entry {
        batch,
        position: 0,
        kind: "flag_student",
        input: &input,
        reason: &outcome.what,
        outcome,
    };
    journal::record(connection, entry)
        .await
        .map_err(server("journal a review"))
}
