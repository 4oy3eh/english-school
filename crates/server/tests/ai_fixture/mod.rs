//! Fake AI providers for the tests of the AI's jobs: one that marks texts
//! (`writing.grade`), writes feedback on a work (`attempt.feedback`) and
//! explains items (`item.explain`), the providers' order, and a round of
//! the app's worker.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use server::{
    ai::{
        jobs::Job,
        provider::Reply,
        provider::{Failure, Provider, ProviderName},
        worker::run_once,
    },
    db,
};
use sqlx::PgPool;

use crate::common::App;

/// A provider that answers every `writing.grade` job with the same result
/// and every `attempt.feedback` job with feedback on the work's skills with
/// the same summary, or fails.
pub struct Marker {
    name: ProviderName,
    /// The `writing.grade` result; `None` fails the call.
    marks: Option<Value>,
    /// The summary of the feedback; `None` fails the call.
    summary: Option<String>,
    /// Calls on `writing.grade` jobs.
    calls: AtomicUsize,
    /// Calls on `attempt.feedback` jobs.
    feedback_calls: AtomicUsize,
    /// The `item.explain` result; `None` fails the call.
    explanation: Option<Value>,
}

impl Marker {
    /// A provider that marks texts with `marks` and writes feedback.
    #[allow(dead_code, reason = "the feedback tests mark no text")]
    pub fn new(name: ProviderName, marks: Option<Value>) -> Arc<Self> {
        Self::with(name, marks, Some("A solid work."))
    }

    /// A provider that writes feedback with `summary`, or fails it, and
    /// fails every text.
    #[allow(dead_code, reason = "the writing tests use the default feedback")]
    pub fn writer(name: ProviderName, summary: Option<&str>) -> Arc<Self> {
        Self::with(name, None, summary)
    }

    /// A provider that explains every item with `explanation`, or fails,
    /// and fails every text.
    #[allow(dead_code, reason = "only the explanation tests explain items")]
    pub fn explainer(name: ProviderName, explanation: Option<Value>) -> Arc<Self> {
        Arc::new(Self {
            explanation,
            ..Self::fields(name, None, Some("A solid work."))
        })
    }

    /// The provider `name` with its answers.
    fn with(name: ProviderName, marks: Option<Value>, summary: Option<&str>) -> Arc<Self> {
        Arc::new(Self::fields(name, marks, summary))
    }

    /// The fields of provider `name`, explaining every item in a sentence.
    fn fields(name: ProviderName, marks: Option<Value>, summary: Option<&str>) -> Self {
        Self {
            name,
            marks,
            summary: summary.map(str::to_owned),
            calls: AtomicUsize::new(0),
            feedback_calls: AtomicUsize::new(0),
            explanation: Some(json!({
                "en": "The text says so.", "uk": "Так сказано в тексті.", "ru": "Так сказано в тексте.",
            })),
        }
    }

    /// Calls on `writing.grade` jobs.
    #[allow(dead_code, reason = "the feedback tests mark no text")]
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// Calls on `attempt.feedback` jobs.
    #[allow(dead_code, reason = "the writing tests do not count them")]
    pub fn feedback_calls(&self) -> usize {
        self.feedback_calls.load(Ordering::SeqCst)
    }

    /// The answer to `job`, or `None` to fail it.
    fn answer(&self, job: &Job) -> Option<Value> {
        if job.kind == "item.explain" {
            return self.explanation.clone();
        }
        if job.kind == "attempt.feedback" {
            self.feedback_calls.fetch_add(1, Ordering::SeqCst);
            let summary = self.summary.as_ref()?;
            let skills: Vec<Value> = (job.input["skills"].as_array().into_iter().flatten())
                .map(|skill| {
                    json!({ "skill": skill, "strengths": "Questions 1 and 2 right.",
                            "weaknesses": "No weakness shows." })
                })
                .collect();
            return Some(json!({ "skills": skills, "summary": summary }));
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.marks.clone()
    }
}

impl Provider for Marker {
    fn name(&self) -> ProviderName {
        self.name
    }

    fn is_available(&self) -> bool {
        true
    }

    fn run<'a>(&'a self, job: &'a Job) -> BoxFuture<'a, Result<Reply, Failure>> {
        Box::pin(async move {
            let model_id = format!("{}-model", self.name.as_str());
            match self.answer(job) {
                Some(result) => Ok(Reply {
                    result,
                    model_id,
                    input_tokens: Some(900),
                    output_tokens: Some(150),
                }),
                None => Err(Failure {
                    model_id: Some(model_id),
                    message: format!("{} is down", self.name.as_str()),
                }),
            }
        })
    }
}

/// The API providers in this order; Claude Code is not present (no skill
/// asked for work), so it is skipped.
pub async fn order(pool: &PgPool, names: &[ProviderName]) -> Result<(), db::Error> {
    sqlx::query("UPDATE ai_providers SET priority = priority + 100, enabled = false")
        .execute(pool)
        .await?;
    for (place, name) in (1_i32..).zip(names) {
        sqlx::query("UPDATE ai_providers SET priority = $1, enabled = true WHERE name = $2")
            .bind(place)
            .bind(name.as_str())
            .execute(pool)
            .await?;
    }
    Ok(())
}

/// Runs the round of the app's worker with `provider` alone; how many
/// calls it made.
pub async fn run(app: &App, provider: &Arc<Marker>) -> Result<usize, db::Error> {
    let providers: Vec<Arc<dyn Provider>> = vec![provider.clone()];
    run_once(app.database.pool(), &providers).await
}
