//! `next_ai_job`, `finish_ai_job` and `fail_ai_job`: Claude Code takes the
//! app's AI jobs whose turn is its own, one at a time, and sends back the
//! result or the failure. The queue's own functions (`crate::ai::jobs`) do
//! the work, as for the app's API providers: the lease, the check of the
//! result's shape by its kind, the log row of every call.

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::shared::{ToolResult, failed};
use crate::{
    AppState,
    ai::{
        jobs::{
            Finish, MAX_ERROR, MAX_MODEL_ID, SKILL_LEASE, claim, complete, fail, load_order,
            mark_skill_seen,
        },
        provider::{Failure, ProviderName, Reply},
    },
};

/// The answer of `next_ai_job`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct NextAnswer {
    /// The job taken, or `null` when none waits for Claude Code.
    pub job: Option<TakenJob>,
}

/// A job Claude Code holds now.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TakenJob {
    /// Job id, for `finish_ai_job` or `fail_ai_job`.
    pub job_id: i64,
    /// What to do, such as `writing.grade`: the `ai-worker` skill says how
    /// for each kind.
    pub kind: String,
    /// The input, in the shape its kind defines.
    pub input: Value,
    /// Seconds Claude Code holds the job; after that it goes to the next
    /// provider and its result is refused.
    pub lease_seconds: u64,
    /// The folder of the exams' pictures on this PC: the files `input`
    /// names (`pictures`) are in it.
    pub assets_dir: String,
}

/// The input of `finish_ai_job`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct FinishParams {
    /// The job, as `next_ai_job` gave it.
    pub job_id: i64,
    /// The result, in the shape the job's kind defines.
    pub result: Value,
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
}

/// The input of `fail_ai_job`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct FailParams {
    /// The job, as `next_ai_job` gave it.
    pub job_id: i64,
    /// Why the job could not be done, in one sentence.
    pub error: String,
    /// Your exact model id, as your system prompt names it.
    pub model_id: String,
}

/// The answer of `finish_ai_job` and `fail_ai_job`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Recorded {
    /// The job.
    pub job_id: i64,
    /// From taking the job to now, in milliseconds.
    pub latency_ms: i64,
}

/// Takes the oldest job whose turn is Claude Code's and holds it for
/// [`SKILL_LEASE`]. Each call also marks Claude Code as present, so the
/// jobs wait for it rather than go to an API.
///
/// # Errors
///
/// The message for the model when the database fails.
pub async fn next(state: &AppState) -> ToolResult<NextAnswer> {
    let pool = &state.pool;
    let error = |error: sqlx::Error| failed("take an AI job", &error);
    mark_skill_seen(pool).await.map_err(error)?;
    let order = load_order(pool, |name| state.ai.is_available(name))
        .await
        .map_err(error)?;
    let Some(job) = claim(pool, ProviderName::ClaudeCode, &order, SKILL_LEASE)
        .await
        .map_err(error)?
    else {
        return Ok(Json(NextAnswer { job: None }));
    };
    let assets_dir = std::path::absolute(&state.assets_dir)
        .map_err(|error| failed("find the assets folder", &error))?;
    Ok(Json(NextAnswer {
        job: Some(TakenJob {
            job_id: job.id,
            kind: job.kind,
            input: job.input,
            lease_seconds: SKILL_LEASE.as_secs(),
            assets_dir: assets_dir.display().to_string(),
        }),
    }))
}

/// Finishes a job Claude Code holds with its result, once the job's kind
/// accepts its shape. Claude Code cannot see its token counts, so the log
/// row has none (`docs/DECISIONS.md`); the latency is the server's.
///
/// # Errors
///
/// The message for the model: a model id out of bounds, a job not held, a
/// result its kind refuses (the job is still held), or the database failed.
pub async fn finish(state: &AppState, params: FinishParams) -> ToolResult<Recorded> {
    let reply = Reply {
        result: params.result,
        model_id: valid_model_id(&params.model_id)?,
        input_tokens: None,
        output_tokens: None,
    };
    let id = params.job_id;
    let finish = complete(&state.pool, id, ProviderName::ClaudeCode, &reply)
        .await
        .map_err(|error| failed("finish an AI job", &error))?;
    recorded(id, finish)
}

/// Gives back a job Claude Code holds and could not do: it goes to the
/// next provider, or fails once every enabled one failed on it.
///
/// # Errors
///
/// The message for the model: an error or a model id out of bounds, a job
/// not held, or the database failed.
pub async fn give_back(state: &AppState, params: FailParams) -> ToolResult<Recorded> {
    let message = params.error.trim();
    if message.is_empty() || message.chars().count() > MAX_ERROR {
        return Err(format!(
            "`error` must say in 1 to {MAX_ERROR} characters why the job could not be done"
        ));
    }
    let failure = Failure {
        model_id: Some(valid_model_id(&params.model_id)?),
        message: message.to_owned(),
    };
    let id = params.job_id;
    let finish = fail(&state.pool, id, ProviderName::ClaudeCode, &failure)
        .await
        .map_err(|error| failed("give back an AI job", &error))?;
    recorded(id, finish)
}

/// `model_id` trimmed, or the message when it is empty or too long.
fn valid_model_id(model_id: &str) -> Result<String, String> {
    let model_id = model_id.trim();
    if model_id.is_empty() || model_id.chars().count() > MAX_MODEL_ID {
        return Err(format!(
            "`model_id` must be your exact model id from your system prompt, 1 to \
             {MAX_MODEL_ID} characters"
        ));
    }
    Ok(model_id.to_owned())
}

/// The answer for `finish` of job `id`, or the message that says what to do
/// next.
fn recorded(id: i64, finish: Finish) -> ToolResult<Recorded> {
    match finish {
        Finish::Recorded { latency_ms } => Ok(Json(Recorded {
            job_id: id,
            latency_ms,
        })),
        Finish::NotHeld => Err(format!(
            "you do not hold job {id}: it is unknown, already finished, or its lease ran out \
             and it went to the next provider; drop it and call `next_ai_job`"
        )),
        Finish::Refused(reason) => Err(format!(
            "job {id} refused the result: {reason}. You still hold the job: fix the result and \
             call `finish_ai_job` again, or give it back with `fail_ai_job`"
        )),
    }
}
