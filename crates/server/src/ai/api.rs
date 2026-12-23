//! The API providers (`OpenAI`, Claude, Gemini) as stubs: available once
//! their key and model are configured, and failing every job until a task
//! needs a real client (step 4.1 builds the Claude Code skill first). A
//! failure passes the job to the next provider.

use std::sync::Arc;

use futures_util::future::BoxFuture;

use super::{
    jobs::Job,
    provider::{Failure, Provider, ProviderName, Reply},
};

/// An API provider whose client is not built yet.
pub struct ApiStub {
    /// Which API.
    name: ProviderName,
    /// The configured model, when the key is configured too.
    model: Option<String>,
}

impl ApiStub {
    /// The stub of `name`, available when the environment variables
    /// `key_variable` and `model_variable` are both set and not empty.
    #[must_use]
    pub fn from_env(name: ProviderName, key_variable: &str, model_variable: &str) -> Self {
        let key_set = std::env::var_os(key_variable).is_some_and(|key| !key.is_empty());
        let model = std::env::var(model_variable)
            .ok()
            .map(|model| model.trim().to_owned())
            .filter(|model| key_set && !model.is_empty());
        Self { name, model }
    }
}

impl Provider for ApiStub {
    fn name(&self) -> ProviderName {
        self.name
    }

    fn is_available(&self) -> bool {
        self.model.is_some()
    }

    fn run<'a>(&'a self, _job: &'a Job) -> BoxFuture<'a, Result<Reply, Failure>> {
        Box::pin(async move {
            Err(Failure {
                model_id: self.model.clone(),
                message: format!("the {} client is not built yet", self.name.as_str()),
            })
        })
    }
}

/// The API providers configured by the environment: `OPENAI_API_KEY` and
/// `AI_OPENAI_MODEL`, `ANTHROPIC_API_KEY` and `AI_CLAUDE_MODEL`,
/// `GEMINI_API_KEY` and `AI_GEMINI_MODEL`.
#[must_use]
pub fn providers_from_env() -> Vec<Arc<dyn Provider>> {
    vec![
        Arc::new(ApiStub::from_env(
            ProviderName::OpenAi,
            "OPENAI_API_KEY",
            "AI_OPENAI_MODEL",
        )),
        Arc::new(ApiStub::from_env(
            ProviderName::ClaudeApi,
            "ANTHROPIC_API_KEY",
            "AI_CLAUDE_MODEL",
        )),
        Arc::new(ApiStub::from_env(
            ProviderName::Gemini,
            "GEMINI_API_KEY",
            "AI_GEMINI_MODEL",
        )),
    ]
}
