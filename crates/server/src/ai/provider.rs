//! The providers of AI work: their names, the trait of those the app calls,
//! and the order a job tries them in.

use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use super::jobs::Job;

/// A provider of AI work, as `ai_providers.name` stores it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
pub enum ProviderName {
    /// A Claude Code skill that asks the app for work over HTTP (`skill`).
    #[serde(rename = "claude_code")]
    ClaudeCode,
    /// The `OpenAI` API.
    #[serde(rename = "openai")]
    OpenAi,
    /// The Claude API.
    #[serde(rename = "claude_api")]
    ClaudeApi,
    /// The Gemini API.
    #[serde(rename = "gemini")]
    Gemini,
}

impl ProviderName {
    /// Every provider.
    pub const ALL: [Self; 4] = [
        Self::ClaudeCode,
        Self::OpenAi,
        Self::ClaudeApi,
        Self::Gemini,
    ];

    /// Its name in the database and the logs.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude_code",
            Self::OpenAi => "openai",
            Self::ClaudeApi => "claude_api",
            Self::Gemini => "gemini",
        }
    }

    /// The provider stored as `value`, if any.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|name| name.as_str() == value)
    }
}

/// What a provider returned for a job.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    /// The job's result, in the shape its kind defines.
    pub result: Value,
    /// The model that answered.
    pub model_id: String,
    /// Tokens read, when the provider reports them.
    pub input_tokens: Option<i32>,
    /// Tokens written, when the provider reports them.
    pub output_tokens: Option<i32>,
}

/// Why a provider did not do a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// The model that was asked, when one was.
    pub model_id: Option<String>,
    /// What went wrong, for the log and the teacher.
    pub message: String,
}

/// A provider the app calls itself (an API). A Claude Code skill is not
/// one: it takes its jobs over HTTP (`skill`), but it is ordered, logged
/// and fallen through like these.
pub trait Provider: Send + Sync {
    /// Which provider it is.
    fn name(&self) -> ProviderName;

    /// Whether it can take a job now (an API needs its key and model
    /// configured).
    fn is_available(&self) -> bool;

    /// Does `job`.
    fn run<'a>(&'a self, job: &'a Job) -> BoxFuture<'a, Result<Reply, Failure>>;
}

/// One row of `ai_providers` as the order needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderRow {
    /// The provider.
    pub name: ProviderName,
    /// The teacher has not turned it off.
    pub enabled: bool,
}

/// The providers a job may go to now, first one first: the enabled rows in
/// the teacher's order (`rows` comes sorted by priority) that are
/// available. A job then goes to the first of them it has not failed on.
pub fn available_order(
    rows: &[ProviderRow],
    is_available: impl Fn(ProviderName) -> bool,
) -> Vec<ProviderName> {
    rows.iter()
        .filter(|row| row.enabled && is_available(row.name))
        .map(|row| row.name)
        .collect()
}

/// Whether `name` can be turned on: Claude Code always (its jobs wait for
/// a skill to ask), an API only when `api_available` says its key and
/// model are configured. One that cannot counts as off wherever the order
/// and the fall through are worked out, whatever its switch says.
pub fn can_be_on(name: ProviderName, api_available: impl Fn(ProviderName) -> bool) -> bool {
    name == ProviderName::ClaudeCode || api_available(name)
}

#[cfg(test)]
mod tests {
    use super::{ProviderName, ProviderRow, available_order, can_be_on};

    const fn row(name: ProviderName, enabled: bool) -> ProviderRow {
        ProviderRow { name, enabled }
    }

    #[test]
    fn the_order_keeps_the_priority_and_skips_the_disabled_and_the_unavailable() {
        let rows = [
            row(ProviderName::Gemini, true),
            row(ProviderName::ClaudeCode, true),
            row(ProviderName::OpenAi, false),
            row(ProviderName::ClaudeApi, true),
        ];

        let order = available_order(&rows, |name| name != ProviderName::ClaudeCode);

        assert_eq!(order, vec![ProviderName::Gemini, ProviderName::ClaudeApi]);
    }

    #[test]
    fn claude_code_can_always_be_on_and_an_api_only_with_its_key() {
        assert!(can_be_on(ProviderName::ClaudeCode, |_| false));
        assert!(!can_be_on(ProviderName::OpenAi, |_| false));
        assert!(can_be_on(ProviderName::Gemini, |name| {
            name == ProviderName::Gemini
        }));
    }

    #[test]
    fn every_name_reads_back() {
        for name in [
            ProviderName::ClaudeCode,
            ProviderName::OpenAi,
            ProviderName::ClaudeApi,
            ProviderName::Gemini,
        ] {
            assert_eq!(ProviderName::parse(name.as_str()), Some(name));
        }
        assert_eq!(ProviderName::parse("unknown"), None);
    }
}
