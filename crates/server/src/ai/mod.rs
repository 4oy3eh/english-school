//! The AI layer (step 4.1): every AI task is a job in Postgres, done by the
//! first available provider in the teacher's order and passed to the next
//! on a failure; every call is logged with its model id, tokens and latency
//! (domain rule 4).
//!
//! - [`jobs`]: the queue: enqueue, take with a lease, finish, fail.
//! - [`kinds`]: what the app does with the result of a kind it knows.
//! - [`provider`]: the providers' names, the trait of those the app calls,
//!   the order.
//! - [`worker`]: the app's worker for the API providers.
//! - [`api`]: the API providers, stubs until a task needs them.
//! - [`skill`]: the routes a Claude Code skill takes its jobs through.
//! - [`settings`]: the teacher's routes for the providers' order.

pub mod api;
pub mod jobs;
pub mod kinds;
pub mod provider;
pub mod settings;
pub mod skill;
pub mod worker;

use std::sync::Arc;

use axum::http::StatusCode;
use provider::{Provider, ProviderName};
use utoipa_axum::router::OpenApiRouter;

use crate::AppState;

/// Tag of the AI operations in the OpenAPI document.
const TAG: &str = "ai";

/// The routes of the AI layer: the skill's and the teacher's.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    skill::routes().merge(settings::routes())
}

/// Logs a failed request and answers `500`.
fn internal_error(operation: &str, error: &dyn std::fmt::Display) -> StatusCode {
    tracing::error!(%error, operation, "AI: request failed");
    StatusCode::INTERNAL_SERVER_ERROR
}

/// The AI providers the app calls and the worker token of the skill.
#[derive(Default)]
pub struct Ai {
    /// The providers the app calls itself (APIs).
    pub providers: Vec<Arc<dyn Provider>>,
    /// The token a Claude Code skill signs in with; empty lets no skill in.
    pub worker_token: String,
}

impl Ai {
    /// Whether one of the app's providers is `name` and can take a job now.
    #[must_use]
    pub fn is_available(&self, name: ProviderName) -> bool {
        worker::is_available(&self.providers, name)
    }

    /// Whether `name` can be turned on: Claude Code always, an API when its
    /// key and model are configured (`provider::can_be_on`).
    #[must_use]
    pub fn can_be_on(&self, name: ProviderName) -> bool {
        provider::can_be_on(name, |api| self.is_available(api))
    }
}
