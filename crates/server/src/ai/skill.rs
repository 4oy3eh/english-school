//! The routes a Claude Code skill works through: take the next job whose
//! turn is Claude Code's, then send its result or its failure. The skill
//! runs on the teacher's PC and signs in with the worker token the server
//! keeps in its data directory ([`TOKEN_FILE`]), never with an account.

use std::{fmt::Write as _, path::Path};

use axum::{
    Json,
    extract::{Path as UrlPath, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error,
    jobs::{Finish, SKILL_LEASE, claim, complete, fail, load_order, mark_skill_seen},
    provider::{Failure, ProviderName, Reply},
};
use crate::{AppState, db};

/// File of the worker token in the data directory.
pub const TOKEN_FILE: &str = "ai-worker-token";

/// Longest model id taken, in characters (as `ai_calls` allows).
const MAX_MODEL_ID: usize = 200;

/// Longest failure message taken, in characters.
const MAX_ERROR: usize = 2000;

/// The routes of the Claude Code skill with their OpenAPI operations.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(claim_job))
        .routes(routes!(send_result))
        .routes(routes!(send_failure))
}

/// The worker token in `data_dir`, made (32 random bytes as hex) and
/// written there on first use.
///
/// # Errors
///
/// Fails when the file cannot be read or written, or the system has no
/// random numbers.
pub fn load_or_create_token(data_dir: &Path) -> Result<String, db::Error> {
    let path = data_dir.join(TOKEN_FILE);
    match std::fs::read_to_string(&path) {
        Ok(token) if !token.trim().is_empty() => return Ok(token.trim().to_owned()),
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| format!("no random numbers: {error}"))?;
    let token = bytes
        .iter()
        .fold(String::with_capacity(64), |mut token, byte| {
            // Writing to a String cannot fail.
            let _ = write!(token, "{byte:02x}");
            token
        });
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(&path, &token)?;
    tracing::info!(path = %path.display(), "AI worker token written");
    Ok(token)
}

/// `Ok` when the request carries `Authorization: Bearer <expected>`; `401`
/// otherwise, and always while the server has no token.
fn authorize(headers: &HeaderMap, expected: &str) -> Result<(), StatusCode> {
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default();
    if !expected.is_empty() && same_in_constant_time(given.as_bytes(), expected.as_bytes()) {
        Ok(())
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

/// Whether `left` and `right` are equal, comparing every byte whatever the
/// first difference, so the time does not tell how much of a guess was
/// right.
fn same_in_constant_time(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0_u8, |difference, (a, b)| difference | (a ^ b))
            == 0
}

/// A job the skill took.
#[derive(Serialize, ToSchema)]
struct ClaimedJob {
    /// Its id, for the result.
    id: i64,
    /// What to do; the skill's instructions say how for each kind.
    kind: String,
    /// The input, in the shape its kind defines.
    #[schema(value_type = Object)]
    input: Value,
    /// Seconds the skill holds the job; after that it goes to the next
    /// provider and its result is refused.
    lease_seconds: u64,
}

/// Takes the oldest job whose turn is Claude Code's. Each call also marks
/// the skill as present, so the jobs wait for it rather than go to an API.
#[utoipa::path(
    post,
    path = "/api/ai/jobs/claim",
    tag = TAG,
    responses(
        (status = OK, description = "The job, held for `lease_seconds`", body = ClaimedJob),
        (status = NO_CONTENT, description = "No job is waiting for Claude Code"),
        (status = UNAUTHORIZED, description = "No worker token, or a wrong one"),
    ),
)]
async fn claim_job(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    authorize(&headers, &state.ai.worker_token)?;
    let pool = &state.pool;
    let error = |error: sqlx::Error| internal_error("claim AI job", &error);
    mark_skill_seen(pool).await.map_err(error)?;
    let order = load_order(pool, |name| state.ai.is_available(name))
        .await
        .map_err(error)?;
    let job = claim(pool, ProviderName::ClaudeCode, &order, SKILL_LEASE)
        .await
        .map_err(error)?;
    Ok(match job {
        Some(job) => Json(ClaimedJob {
            id: job.id,
            kind: job.kind,
            input: job.input,
            lease_seconds: SKILL_LEASE.as_secs(),
        })
        .into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    })
}

/// The skill's result of a job.
#[derive(Deserialize, ToSchema)]
struct SkillResult {
    /// The result, in the shape the job's kind defines.
    #[schema(value_type = Object)]
    result: Value,
    /// The model the skill ran on, as Claude Code names it.
    model_id: String,
}

/// Finishes a job the skill holds with its result. The skill cannot see
/// its token counts, so the log row has none; the latency is the server's.
#[utoipa::path(
    post,
    path = "/api/ai/jobs/{id}/result",
    tag = TAG,
    params(("id" = i64, Path, description = "Job id")),
    request_body = SkillResult,
    responses(
        (status = NO_CONTENT, description = "The job is done"),
        (status = UNAUTHORIZED, description = "No worker token, or a wrong one"),
        (status = CONFLICT, description = "The skill does not hold the job: unknown, finished, or its lease ran out"),
        (status = UNPROCESSABLE_ENTITY, description = "The model id is empty or longer than 200 characters, or the result does not have the shape its kind needs: the body says why, and the skill still holds the job", body = String),
    ),
)]
async fn send_result(
    State(state): State<AppState>,
    headers: HeaderMap,
    UrlPath(id): UrlPath<i64>,
    Json(body): Json<SkillResult>,
) -> Result<StatusCode, Response> {
    authorize(&headers, &state.ai.worker_token).map_err(IntoResponse::into_response)?;
    let model_id = valid_model_id(&body.model_id).map_err(IntoResponse::into_response)?;
    let reply = Reply {
        result: body.result,
        model_id,
        input_tokens: None,
        output_tokens: None,
    };
    let finish = complete(&state.pool, id, ProviderName::ClaudeCode, &reply)
        .await
        .map_err(|error| internal_error("finish AI job", &error).into_response())?;
    match finish {
        Finish::Refused(reason) => Err((StatusCode::UNPROCESSABLE_ENTITY, reason).into_response()),
        finish => answer(&finish).map_err(IntoResponse::into_response),
    }
}

/// Why the skill did not do a job.
#[derive(Deserialize, ToSchema)]
struct SkillFailure {
    /// What went wrong, up to 2000 characters.
    error: String,
    /// The model the skill ran on, when it knows it.
    model_id: Option<String>,
}

/// Gives back a job the skill holds and could not do: it goes to the next
/// provider, or fails once every enabled one failed on it.
#[utoipa::path(
    post,
    path = "/api/ai/jobs/{id}/failure",
    tag = TAG,
    params(("id" = i64, Path, description = "Job id")),
    request_body = SkillFailure,
    responses(
        (status = NO_CONTENT, description = "The failure is written"),
        (status = UNAUTHORIZED, description = "No worker token, or a wrong one"),
        (status = CONFLICT, description = "The skill does not hold the job: unknown, finished, or its lease ran out"),
        (status = UNPROCESSABLE_ENTITY, description = "The error is empty or longer than 2000 characters, or the model id is empty or longer than 200"),
    ),
)]
async fn send_failure(
    State(state): State<AppState>,
    headers: HeaderMap,
    UrlPath(id): UrlPath<i64>,
    Json(body): Json<SkillFailure>,
) -> Result<StatusCode, StatusCode> {
    authorize(&headers, &state.ai.worker_token)?;
    let message = body.error.trim();
    if message.is_empty() || message.chars().count() > MAX_ERROR {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let failure = Failure {
        model_id: body.model_id.as_deref().map(valid_model_id).transpose()?,
        message: message.to_owned(),
    };
    let api_available = |name: ProviderName| state.ai.is_available(name);
    let finish = fail(
        &state.pool,
        id,
        ProviderName::ClaudeCode,
        &failure,
        api_available,
    )
    .await
    .map_err(|error| internal_error("fail AI job", &error))?;
    answer(&finish)
}

/// `model_id` trimmed, or `422` when it is empty or too long.
fn valid_model_id(model_id: &str) -> Result<String, StatusCode> {
    let model_id = model_id.trim();
    if model_id.is_empty() || model_id.chars().count() > MAX_MODEL_ID {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    Ok(model_id.to_owned())
}

/// `204` when written, `409` when the skill did not hold the job.
fn answer(finish: &Finish) -> Result<StatusCode, StatusCode> {
    match finish {
        Finish::Recorded { .. } => Ok(StatusCode::NO_CONTENT),
        Finish::NotHeld => Err(StatusCode::CONFLICT),
        Finish::Refused(_) => Err(StatusCode::UNPROCESSABLE_ENTITY),
    }
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue, StatusCode, header};

    use super::{authorize, load_or_create_token, same_in_constant_time};

    fn bearer(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Ok(value) = HeaderValue::from_str(&format!("Bearer {token}")) {
            headers.insert(header::AUTHORIZATION, value);
        }
        headers
    }

    #[test]
    fn only_the_right_token_gets_in() {
        assert_eq!(authorize(&bearer("secret"), "secret"), Ok(()));
        assert_eq!(
            authorize(&bearer("secreT"), "secret"),
            Err(StatusCode::UNAUTHORIZED)
        );
        assert_eq!(
            authorize(&bearer("secret2"), "secret"),
            Err(StatusCode::UNAUTHORIZED)
        );
        assert_eq!(
            authorize(&HeaderMap::new(), "secret"),
            Err(StatusCode::UNAUTHORIZED)
        );
        // A server without a token lets nobody in, not even an empty token.
        assert_eq!(authorize(&bearer(""), ""), Err(StatusCode::UNAUTHORIZED));
        assert!(!same_in_constant_time(b"ab", b"abc"));
    }

    #[test]
    fn the_token_is_made_once_and_kept() -> Result<(), crate::db::Error> {
        let dir = tempfile::tempdir()?;

        let first = load_or_create_token(dir.path())?;
        let second = load_or_create_token(dir.path())?;

        assert_eq!(first.len(), 64);
        assert!(first.chars().all(|character| character.is_ascii_hexdigit()));
        assert_eq!(first, second);
        Ok(())
    }
}
