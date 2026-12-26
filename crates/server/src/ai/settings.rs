//! The teacher's settings of the AI layer: the providers' order, which of
//! them are on, whether each could take a job now, and the language the AI
//! writes the feedback on a work in.

use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{Ai, TAG, internal_error, jobs::SKILL_PRESENT_FOR, provider::ProviderName};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    login,
};

/// The teacher's routes of the AI layer with their OpenAPI operations.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_providers, set_providers))
        .routes(routes!(get_feedback_language, set_feedback_language))
}

/// One provider, in the teacher's order.
#[derive(Serialize, ToSchema)]
struct ProviderState {
    /// Which provider.
    name: ProviderName,
    /// The teacher turned it on and it can be on: it gets jobs when it is
    /// ready. One that cannot be on (`configured` is false) is off,
    /// whatever was saved for it.
    enabled: bool,
    /// It can be turned on: `claude_code` always (its jobs wait for the
    /// skill), an API when its key and model are set in the server's
    /// environment.
    configured: bool,
    /// It could take a job now, on or off: for `claude_code`, a skill asked
    /// for work in the last 15 minutes; for an API, its key and model are
    /// set in the server's environment.
    ready: bool,
    /// `claude_code`: seconds since a skill last asked for work, by the
    /// server's clock; `null` when none ever did, and for an API.
    seen_seconds_ago: Option<i64>,
}

/// The providers in the teacher's order, first one first.
#[utoipa::path(
    get,
    path = "/api/ai/providers",
    tag = TAG,
    responses(
        (status = OK, description = "The providers in the teacher's order", body = Vec<ProviderState>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn get_providers(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<Vec<ProviderState>>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let providers = read_providers(&state)
        .await
        .map_err(|error| internal_error("read the AI providers", &error))?;
    Ok(Json(providers))
}

/// One provider of the new order.
#[derive(Deserialize, ToSchema)]
struct ProviderSetting {
    /// Which provider.
    name: ProviderName,
    /// Whether it gets jobs.
    enabled: bool,
}

/// Why the server did not take a change.
#[derive(Serialize, ToSchema)]
struct Refusal {
    /// A sentence for the teacher.
    reason: String,
}

/// Sets the providers' order and turns each on or off. The list names
/// every provider once, first one first; one that cannot be on (an API
/// without its key or model) cannot be turned on.
#[utoipa::path(
    put,
    path = "/api/ai/providers",
    tag = TAG,
    request_body = Vec<ProviderSetting>,
    responses(
        (status = OK, description = "The providers in the new order", body = Vec<ProviderState>),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = UNPROCESSABLE_ENTITY, description = "The list leaves out a provider or names one twice (no body), or turns on an API without its key or model (the body says which)", body = Refusal),
    ),
)]
async fn set_providers(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(settings): Json<Vec<ProviderSetting>>,
) -> Result<Json<Vec<ProviderState>>, Response> {
    login::require(&auth, Role::Teacher)
        .await
        .map_err(IntoResponse::into_response)?;
    if !names_every_provider_once(&settings) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY.into_response());
    }
    if let Some(refused) = turns_on_one_that_cannot_be(&state.ai, &settings) {
        return Err(refused);
    }
    let error =
        |error: sqlx::Error| internal_error("save the AI providers' order", &error).into_response();
    save_order(&state.pool, &settings).await.map_err(error)?;
    let order: Vec<&str> = settings
        .iter()
        .map(|setting| setting.name.as_str())
        .collect();
    let off: Vec<&str> = settings
        .iter()
        .filter(|setting| !setting.enabled)
        .map(|setting| setting.name.as_str())
        .collect();
    tracing::info!(?order, ?off, "AI providers' order set");
    Ok(Json(read_providers(&state).await.map_err(error)?))
}

/// `422` with the reason when `settings` turns on a provider that cannot
/// be on (an API without its key or model).
fn turns_on_one_that_cannot_be(ai: &Ai, settings: &[ProviderSetting]) -> Option<Response> {
    let setting = settings
        .iter()
        .find(|setting| setting.enabled && !ai.can_be_on(setting.name))?;
    let provider = setting.name.as_str();
    tracing::warn!(provider, "AI provider not turned on: no key or model");
    let reason = format!(
        "{provider} has no key or model in the server's environment, so it cannot be turned on"
    );
    Some((StatusCode::UNPROCESSABLE_ENTITY, Json(Refusal { reason })).into_response())
}

/// Whether `settings` names each provider exactly once.
fn names_every_provider_once(settings: &[ProviderSetting]) -> bool {
    settings.len() == ProviderName::ALL.len()
        && ProviderName::ALL
            .iter()
            .all(|name| settings.iter().any(|setting| setting.name == *name))
}

/// Writes the order and the switches in one transaction. `priority` is
/// unique and checked row by row, so every provider first moves out of the
/// way (`+ 100`), then takes its place.
async fn save_order(pool: &PgPool, settings: &[ProviderSetting]) -> Result<(), sqlx::Error> {
    let names: Vec<String> = settings
        .iter()
        .map(|setting| setting.name.as_str().to_owned())
        .collect();
    let enabled: Vec<bool> = settings.iter().map(|setting| setting.enabled).collect();
    let mut transaction = pool.begin().await?;
    sqlx::query!("UPDATE ai_providers SET priority = priority + 100")
        .execute(&mut *transaction)
        .await?;
    sqlx::query!(
        r#"UPDATE ai_providers AS p
           SET priority = n.place, enabled = n.enabled
           FROM unnest($1::text[], $2::boolean[]) WITH ORDINALITY AS n(name, enabled, place)
           WHERE p.name = n.name"#,
        &names,
        &enabled
    )
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// The providers in the teacher's order with whether each is ready.
async fn read_providers(state: &AppState) -> Result<Vec<ProviderState>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT name, enabled,
                  floor(extract(epoch FROM clock_timestamp() - seen_at))::bigint
                      AS seen_seconds_ago
           FROM ai_providers ORDER BY priority"#
    )
    .fetch_all(&state.pool)
    .await?;
    let present_for = i64::try_from(SKILL_PRESENT_FOR.as_secs()).unwrap_or(i64::MAX);
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let name = ProviderName::parse(&row.name)?;
            let configured = state.ai.can_be_on(name);
            let ready = match name {
                ProviderName::ClaudeCode => row
                    .seen_seconds_ago
                    .is_some_and(|seconds| seconds < present_for),
                _ => state.ai.is_available(name),
            };
            Some(ProviderState {
                name,
                enabled: row.enabled && configured,
                configured,
                ready,
                seen_seconds_ago: row.seen_seconds_ago,
            })
        })
        .collect())
}

/// The language the AI writes the feedback on a work in: the school picks
/// it once, for the report the parents read (step 4.2b).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum FeedbackLanguage {
    /// English.
    En,
    /// Ukrainian.
    Uk,
    /// Russian.
    Ru,
}

impl FeedbackLanguage {
    /// Its code, as stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Uk => "uk",
            Self::Ru => "ru",
        }
    }

    /// Its name in English, as the prompt says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Uk => "Ukrainian",
            Self::Ru => "Russian",
        }
    }

    /// The language of a stored code.
    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        [Self::En, Self::Uk, Self::Ru]
            .into_iter()
            .find(|language| language.as_str() == code)
    }
}

/// The feedback's language, in a request or an answer.
#[derive(Serialize, Deserialize, ToSchema)]
struct LanguageSetting {
    /// The language.
    language: FeedbackLanguage,
}

/// The language the school's feedback is written in.
///
/// # Errors
///
/// Fails when the database fails or holds an unknown code.
pub async fn feedback_language(
    connection: &mut PgConnection,
) -> Result<FeedbackLanguage, crate::db::Error> {
    let code = sqlx::query_scalar!("SELECT feedback_language FROM school_settings")
        .fetch_one(connection)
        .await?;
    FeedbackLanguage::parse(&code).ok_or_else(|| format!("unknown language {code}").into())
}

/// The language the AI writes the feedback on a work in.
#[utoipa::path(
    get,
    path = "/api/ai/feedback-language",
    tag = TAG,
    responses(
        (status = OK, description = "The language", body = LanguageSetting),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn get_feedback_language(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<LanguageSetting>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let read = async {
        let mut connection = state.pool.acquire().await?;
        feedback_language(&mut connection).await
    };
    let language = read
        .await
        .map_err(|error| internal_error("read the feedback's language", &*error))?;
    Ok(Json(LanguageSetting { language }))
}

/// Sets the language the AI writes the next feedback in; feedback written
/// before keeps its language.
#[utoipa::path(
    put,
    path = "/api/ai/feedback-language",
    tag = TAG,
    request_body = LanguageSetting,
    responses(
        (status = OK, description = "The language set", body = LanguageSetting),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = UNPROCESSABLE_ENTITY, description = "Not one of the languages"),
    ),
)]
async fn set_feedback_language(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(setting): Json<LanguageSetting>,
) -> Result<Json<LanguageSetting>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    sqlx::query!(
        "UPDATE school_settings SET feedback_language = $1",
        setting.language.as_str()
    )
    .execute(&state.pool)
    .await
    .map_err(|error| internal_error("save the feedback's language", &error))?;
    tracing::info!(
        language = setting.language.as_str(),
        "feedback's language set"
    );
    Ok(Json(setting))
}
