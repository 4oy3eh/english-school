//! Integration tests of the AI layer (step 4.1) with fake providers: the
//! teacher's order, the fall through on a failure, a job done once when two
//! workers take it, the log row of every call, a Claude Code skill
//! taking its jobs over HTTP, a job that ends failed when no provider is
//! left or its retries ran out, and the teacher setting the order (an API
//! without its key cannot be turned on).

mod common;

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::{App, test_database::TestDatabase};
use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use server::{
    AppState,
    ai::{
        Ai,
        jobs::{self, APP_LEASE, Job, LEASE_RAN_OUT},
        provider::{Failure, Provider, ProviderName, Reply},
        worker::run_once,
    },
    db,
    flashcards::Config,
    router,
};
use sqlx::PgPool;
use tower::ServiceExt;

/// The worker token of the tests' skill.
const TOKEN: &str = "test-worker-token";

/// A provider that answers every job the same way and counts its calls.
struct Fake {
    name: ProviderName,
    available: bool,
    fails: bool,
    /// How long each call takes: long enough for two workers to overlap.
    delay: Duration,
    calls: AtomicUsize,
}

impl Fake {
    fn new(name: ProviderName) -> Self {
        Self {
            name,
            available: true,
            fails: false,
            delay: Duration::ZERO,
            calls: AtomicUsize::new(0),
        }
    }

    fn failing(name: ProviderName) -> Self {
        Self {
            fails: true,
            ..Self::new(name)
        }
    }

    fn unavailable(name: ProviderName) -> Self {
        Self {
            available: false,
            ..Self::new(name)
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Provider for Fake {
    fn name(&self) -> ProviderName {
        self.name
    }

    fn is_available(&self) -> bool {
        self.available
    }

    fn run<'a>(&'a self, job: &'a Job) -> BoxFuture<'a, Result<Reply, Failure>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(self.delay).await;
            let model_id = format!("{}-model", self.name.as_str());
            if self.fails {
                return Err(Failure {
                    model_id: Some(model_id),
                    message: format!("{} is down", self.name.as_str()),
                });
            }
            Ok(Reply {
                result: json!({ "echo": job.input, "by": self.name.as_str() }),
                model_id,
                input_tokens: Some(120),
                output_tokens: Some(30),
            })
        })
    }
}

/// Sets the teacher's order to `names`, first one first; the providers
/// not named go after them.
async fn set_order(pool: &PgPool, names: &[ProviderName]) -> Result<(), db::Error> {
    sqlx::query("UPDATE ai_providers SET priority = priority + 100")
        .execute(pool)
        .await?;
    for (place, name) in (1_i32..).zip(names) {
        sqlx::query("UPDATE ai_providers SET priority = $1 WHERE name = $2")
            .bind(place)
            .bind(name.as_str())
            .execute(pool)
            .await?;
    }
    Ok(())
}

/// Turns the providers `names` off.
async fn disable(pool: &PgPool, names: &[ProviderName]) -> Result<(), db::Error> {
    for name in names {
        sqlx::query("UPDATE ai_providers SET enabled = false WHERE name = $1")
            .bind(name.as_str())
            .execute(pool)
            .await?;
    }
    Ok(())
}

/// Status, provider and result of job `id`.
async fn job_row(pool: &PgPool, id: i64) -> Result<(String, String, Option<Value>), db::Error> {
    Ok(
        sqlx::query_as("SELECT status, coalesce(provider, ''), result FROM ai_jobs WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await?,
    )
}

/// One `ai_calls` row: provider, model id, input and output tokens,
/// latency, outcome, error.
type CallRow = (
    String,
    Option<String>,
    Option<i32>,
    Option<i32>,
    i64,
    String,
    Option<String>,
);

/// The log rows of job `id` in order.
async fn calls_of(pool: &PgPool, id: i64) -> Result<Vec<CallRow>, db::Error> {
    Ok(sqlx::query_as(
        "SELECT provider, model_id, input_tokens, output_tokens, latency_ms, outcome, error
         FROM ai_calls WHERE job_id = $1 ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?)
}

fn shared(fakes: &[&Arc<Fake>]) -> Vec<Arc<dyn Provider>> {
    fakes
        .iter()
        .map(|fake| Arc::clone(fake) as Arc<dyn Provider>)
        .collect()
}

#[tokio::test]
async fn a_job_goes_to_the_first_available_provider_in_the_teachers_order() -> Result<(), db::Error>
{
    let database = TestDatabase::migrated().await?;
    let pool = database.pool();
    // Claude Code first, but no skill came by; the Claude API is not
    // configured; Gemini is next.
    set_order(
        pool,
        &[
            ProviderName::ClaudeCode,
            ProviderName::ClaudeApi,
            ProviderName::Gemini,
            ProviderName::OpenAi,
        ],
    )
    .await?;
    let claude_api = Arc::new(Fake::unavailable(ProviderName::ClaudeApi));
    let gemini = Arc::new(Fake::new(ProviderName::Gemini));
    let openai = Arc::new(Fake::new(ProviderName::OpenAi));
    let job = jobs::enqueue(pool, "test.echo", &json!({ "text": "hello" })).await?;

    let calls = run_once(pool, &shared(&[&openai, &claude_api, &gemini])).await?;

    assert_eq!(calls, 1);
    assert_eq!(
        (claude_api.calls(), gemini.calls(), openai.calls()),
        (0, 1, 0)
    );
    let (status, provider, result) = job_row(pool, job).await?;
    assert_eq!((status.as_str(), provider.as_str()), ("done", "gemini"));
    assert_eq!(
        result,
        Some(json!({ "echo": { "text": "hello" }, "by": "gemini" }))
    );
    database.stop().await
}

#[tokio::test]
async fn a_failing_provider_passes_the_job_to_the_next_and_every_call_is_logged()
-> Result<(), db::Error> {
    let database = TestDatabase::migrated().await?;
    let pool = database.pool();
    set_order(pool, &[ProviderName::OpenAi, ProviderName::Gemini]).await?;
    let openai = Arc::new(Fake::failing(ProviderName::OpenAi));
    let gemini = Arc::new(Fake::new(ProviderName::Gemini));
    let job = jobs::enqueue(pool, "test.echo", &json!({})).await?;

    let calls = run_once(pool, &shared(&[&openai, &gemini])).await?;

    assert_eq!(calls, 2);
    assert_eq!(job_row(pool, job).await?.0, "done");
    let rows = calls_of(pool, job).await?;
    assert_eq!(rows.len(), 2);
    let (provider, model, input, output, latency, outcome, error) = &rows[0];
    assert_eq!(
        (provider.as_str(), model.as_deref(), outcome.as_str()),
        ("openai", Some("openai-model"), "failed")
    );
    assert_eq!(
        (*input, *output, error.as_deref()),
        (None, None, Some("openai is down"))
    );
    assert!(*latency >= 0);
    let (provider, model, input, output, _, outcome, error) = &rows[1];
    assert_eq!(
        (provider.as_str(), model.as_deref(), outcome.as_str()),
        ("gemini", Some("gemini-model"), "done")
    );
    assert_eq!(
        (*input, *output, error.as_deref()),
        (Some(120), Some(30), None)
    );
    database.stop().await
}

#[tokio::test]
async fn a_job_fails_once_every_enabled_provider_failed_on_it() -> Result<(), db::Error> {
    let database = TestDatabase::migrated().await?;
    let pool = database.pool();
    disable(pool, &[ProviderName::ClaudeCode, ProviderName::ClaudeApi]).await?;
    let openai = Arc::new(Fake::failing(ProviderName::OpenAi));
    let gemini = Arc::new(Fake::failing(ProviderName::Gemini));
    let job = jobs::enqueue(pool, "test.echo", &json!({})).await?;

    run_once(pool, &shared(&[&openai, &gemini])).await?;
    // A provider that failed on a job never gets it again.
    run_once(pool, &shared(&[&openai, &gemini])).await?;

    assert_eq!((openai.calls(), gemini.calls()), (1, 1));
    let error: (String, Option<String>) =
        sqlx::query_as("SELECT status, error FROM ai_jobs WHERE id = $1")
            .bind(job)
            .fetch_one(pool)
            .await?;
    assert_eq!(error.0, "failed");
    assert!(error.1.is_some_and(|message| message.ends_with("is down")));
    database.stop().await
}

#[tokio::test]
async fn a_job_is_done_once_when_two_workers_take_it() -> Result<(), db::Error> {
    let database = TestDatabase::migrated().await?;
    let pool = database.pool();
    set_order(pool, &[ProviderName::OpenAi]).await?;
    let openai = Arc::new(Fake {
        delay: Duration::from_millis(50),
        ..Fake::new(ProviderName::OpenAi)
    });
    let providers = shared(&[&openai]);
    let mut ids = Vec::new();
    for number in 0..8 {
        ids.push(jobs::enqueue(pool, "test.echo", &json!({ "number": number })).await?);
    }

    let (first, second) = tokio::join!(run_once(pool, &providers), run_once(pool, &providers));

    assert_eq!(first? + second?, 8);
    assert_eq!(openai.calls(), 8);
    for id in ids {
        assert_eq!(job_row(pool, id).await?.0, "done");
        assert_eq!(calls_of(pool, id).await?.len(), 1);
    }
    database.stop().await
}

/// The router over `pool` with the API providers `providers` and the
/// worker token [`TOKEN`].
fn skill_router(pool: &PgPool, providers: Vec<Arc<dyn Provider>>) -> Result<Router, db::Error> {
    let mut state = AppState::new(pool.clone(), Config::default(), PathBuf::new())?;
    state.ai = Arc::new(Ai {
        providers,
        worker_token: TOKEN.to_owned(),
    });
    Ok(router(state))
}

/// Sends a POST as the skill would, with `token`; the status and the JSON
/// body (`Null` when empty).
async fn skill_post(
    router: &Router,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> Result<(StatusCode, Value), db::Error> {
    let mut request = Request::post(uri);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = match body {
        Some(body) => request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))?,
        None => request.body(Body::empty())?,
    };
    let response = router.clone().oneshot(request).await?;
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await?;
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };
    Ok((status, json))
}

#[tokio::test]
async fn the_skill_takes_a_job_and_sends_its_result() -> Result<(), db::Error> {
    let database = TestDatabase::migrated().await?;
    let pool = database.pool();
    let router = skill_router(pool, Vec::new())?;
    let job = jobs::enqueue(pool, "test.echo", &json!({ "text": "hi" })).await?;
    let claim = "/api/ai/jobs/claim";

    assert_eq!(
        skill_post(&router, claim, None, None).await?.0,
        StatusCode::UNAUTHORIZED
    );
    let wrong = skill_post(&router, claim, Some("wrong"), None).await?;
    assert_eq!(wrong.0, StatusCode::UNAUTHORIZED);
    let (status, taken) = skill_post(&router, claim, Some(TOKEN), None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(taken["id"], job);
    assert_eq!(taken["kind"], "test.echo");
    assert_eq!(taken["input"], json!({ "text": "hi" }));
    assert_eq!(taken["lease_seconds"], 900);
    assert_eq!(
        skill_post(&router, claim, Some(TOKEN), None).await?.0,
        StatusCode::NO_CONTENT
    );

    let uri = format!("/api/ai/jobs/{job}/result");
    let body = json!({ "result": { "answer": 42 }, "model_id": "claude-opus-5-5" });
    let sent = skill_post(&router, &uri, Some(TOKEN), Some(body.clone())).await?;
    assert_eq!(sent.0, StatusCode::NO_CONTENT);
    let again = skill_post(&router, &uri, Some(TOKEN), Some(body)).await?;
    assert_eq!(again.0, StatusCode::CONFLICT);

    let (status, provider, result) = job_row(pool, job).await?;
    assert_eq!(
        (status.as_str(), provider.as_str()),
        ("done", "claude_code")
    );
    assert_eq!(result, Some(json!({ "answer": 42 })));
    let rows = calls_of(pool, job).await?;
    assert_eq!(rows.len(), 1);
    let (provider, model, input, output, _, outcome, _) = &rows[0];
    assert_eq!(
        (provider.as_str(), model.as_deref(), outcome.as_str()),
        ("claude_code", Some("claude-opus-5-5"), "done")
    );
    assert_eq!((*input, *output), (None, None));
    database.stop().await
}

#[tokio::test]
async fn jobs_wait_for_the_skill_only_while_it_comes_by() -> Result<(), db::Error> {
    let database = TestDatabase::migrated().await?;
    let pool = database.pool();
    let openai = Arc::new(Fake::new(ProviderName::OpenAi));
    let router = skill_router(pool, shared(&[&openai]))?;

    // The skill asks for work: Claude Code is present and first.
    let polled = skill_post(&router, "/api/ai/jobs/claim", Some(TOKEN), None).await?;
    assert_eq!(polled.0, StatusCode::NO_CONTENT);
    let waiting = jobs::enqueue(pool, "test.echo", &json!({})).await?;
    assert_eq!(run_once(pool, &shared(&[&openai])).await?, 0);
    assert_eq!(job_row(pool, waiting).await?.0, "pending");

    // The skill has not come by for longer than it may hold a job.
    sqlx::query("UPDATE ai_providers SET seen_at = now() - interval '1 hour'")
        .execute(pool)
        .await?;
    assert_eq!(run_once(pool, &shared(&[&openai])).await?, 1);
    assert_eq!(job_row(pool, waiting).await?.1, "openai");
    database.stop().await
}

#[tokio::test]
async fn a_skill_failure_or_a_lease_that_ran_out_passes_the_job_on() -> Result<(), db::Error> {
    let database = TestDatabase::migrated().await?;
    let pool = database.pool();
    let openai = Arc::new(Fake::new(ProviderName::OpenAi));
    let router = skill_router(pool, shared(&[&openai]))?;
    let claim = "/api/ai/jobs/claim";
    let given_back = jobs::enqueue(pool, "test.echo", &json!({})).await?;
    let forgotten = jobs::enqueue(pool, "test.echo", &json!({})).await?;

    assert_eq!(
        skill_post(&router, claim, Some(TOKEN), None).await?.1["id"],
        given_back
    );
    let uri = format!("/api/ai/jobs/{given_back}/failure");
    let empty = skill_post(&router, &uri, Some(TOKEN), Some(json!({ "error": " " }))).await?;
    assert_eq!(empty.0, StatusCode::UNPROCESSABLE_ENTITY);
    let failure = json!({ "error": "the essay is not in English", "model_id": "claude-opus-5-5" });
    let sent = skill_post(&router, &uri, Some(TOKEN), Some(failure)).await?;
    assert_eq!(sent.0, StatusCode::NO_CONTENT);

    assert_eq!(
        skill_post(&router, claim, Some(TOKEN), None).await?.1["id"],
        forgotten
    );
    sqlx::query("UPDATE ai_jobs SET lease_until = now() - interval '1 second' WHERE id = $1")
        .bind(forgotten)
        .execute(pool)
        .await?;
    let api_available = |name: ProviderName| name == ProviderName::OpenAi;
    assert_eq!(jobs::expire_leases(pool, api_available).await?, 1);
    let late = json!({ "result": {}, "model_id": "claude-opus-5-5" });
    let uri = format!("/api/ai/jobs/{forgotten}/result");
    assert_eq!(
        skill_post(&router, &uri, Some(TOKEN), Some(late)).await?.0,
        StatusCode::CONFLICT
    );
    let lease_row = &calls_of(pool, forgotten).await?[0];
    assert_eq!(
        (lease_row.1.as_deref(), lease_row.6.as_deref()),
        (None, Some(LEASE_RAN_OUT))
    );

    // The skill is still present, but both jobs failed on it: OpenAI is next.
    assert_eq!(run_once(pool, &shared(&[&openai])).await?, 2);
    for id in [given_back, forgotten] {
        let (status, provider, _) = job_row(pool, id).await?;
        assert_eq!((status.as_str(), provider.as_str()), ("done", "openai"));
    }
    database.stop().await
}

/// Status and error of job `id`.
async fn outcome_of(pool: &PgPool, id: i64) -> Result<(String, Option<String>), db::Error> {
    Ok(
        sqlx::query_as("SELECT status, error FROM ai_jobs WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await?,
    )
}

#[tokio::test]
async fn a_job_the_skill_fails_ends_failed_when_no_api_has_its_key() -> Result<(), db::Error> {
    let database = TestDatabase::migrated().await?;
    let pool = database.pool();
    // Every provider is on, as the app starts, but no API has its key.
    let router = skill_router(pool, Vec::new())?;
    let job = jobs::enqueue(pool, "test.echo", &json!({})).await?;
    let claimed = skill_post(&router, "/api/ai/jobs/claim", Some(TOKEN), None).await?;
    assert_eq!(claimed.1["id"], job);

    let uri = format!("/api/ai/jobs/{job}/failure");
    let failure = json!({ "error": "the essay is not in English" });
    let sent = skill_post(&router, &uri, Some(TOKEN), Some(failure)).await?;

    assert_eq!(sent.0, StatusCode::NO_CONTENT);
    assert_eq!(
        outcome_of(pool, job).await?,
        (
            "failed".to_owned(),
            Some("the essay is not in English".to_owned())
        )
    );
    database.stop().await
}

#[tokio::test]
async fn a_job_ends_failed_once_its_retries_run_out() -> Result<(), db::Error> {
    let database = TestDatabase::migrated().await?;
    let pool = database.pool();
    // Every provider is on and set up; no skill came by, so the three APIs
    // try in turn, and Claude Code is left untried.
    let openai = Arc::new(Fake::failing(ProviderName::OpenAi));
    let claude_api = Arc::new(Fake::failing(ProviderName::ClaudeApi));
    let gemini = Arc::new(Fake::failing(ProviderName::Gemini));
    let job = jobs::enqueue(pool, "test.echo", &json!({})).await?;

    let calls = run_once(pool, &shared(&[&openai, &claude_api, &gemini])).await?;

    assert_eq!(usize::try_from(jobs::MAX_FAILURES)?, 3);
    assert_eq!(calls, 3);
    assert_eq!(
        outcome_of(pool, job).await?,
        ("failed".to_owned(), Some("gemini is down".to_owned()))
    );
    database.stop().await
}

/// The providers' names in the order `GET /api/ai/providers` lists them.
fn names_of(providers: &Value) -> Vec<&str> {
    providers
        .as_array()
        .map_or_default(|list| list.iter().filter_map(|row| row["name"].as_str()).collect())
}

/// Checks the queue follows the order Gemini, `OpenAI`, Claude API (Claude
/// Code turned off): a new job is Gemini's turn, not `OpenAI`'s.
async fn assert_the_queue_follows_the_new_order(pool: &PgPool) -> Result<(), db::Error> {
    let order = jobs::load_order(pool, |_| true).await?;
    assert_eq!(
        order,
        [
            ProviderName::Gemini,
            ProviderName::OpenAi,
            ProviderName::ClaudeApi
        ]
    );
    let id = jobs::enqueue(pool, "test.echo", &json!({})).await?;
    assert!(
        jobs::claim(pool, ProviderName::OpenAi, &order, APP_LEASE)
            .await?
            .is_none()
    );
    let taken = jobs::claim(pool, ProviderName::Gemini, &order, APP_LEASE).await?;
    assert_eq!(taken.map(|job| job.id), Some(id));
    Ok(())
}

/// The app with every API set up (fakes with their key and model).
async fn app_with_every_api() -> Result<App, db::Error> {
    let apis = [
        ProviderName::OpenAi,
        ProviderName::ClaudeApi,
        ProviderName::Gemini,
    ];
    App::start_with_ai(Ai {
        providers: apis
            .into_iter()
            .map(|name| Arc::new(Fake::new(name)) as Arc<dyn Provider>)
            .collect(),
        worker_token: String::new(),
    })
    .await
}

#[tokio::test]
async fn a_teacher_sets_the_order_and_the_next_job_follows_it() -> Result<(), db::Error> {
    let app = app_with_every_api().await?;
    let pool = app.database.pool();
    let teacher = app.login("teacher").await?;

    let (status, before, _) = app
        .call("GET", "/api/ai/providers", Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        names_of(&before),
        ["claude_code", "openai", "claude_api", "gemini"]
    );
    assert_eq!(
        before[0],
        json!({ "name": "claude_code", "enabled": true, "configured": true, "ready": false,
                "seen_seconds_ago": null })
    );

    let order = json!([
        { "name": "gemini", "enabled": true },
        { "name": "claude_code", "enabled": false },
        { "name": "openai", "enabled": true },
        { "name": "claude_api", "enabled": true },
    ]);
    let (status, after, _) = app
        .call("PUT", "/api/ai/providers", Some(&teacher), Some(order))
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        names_of(&after),
        ["gemini", "claude_code", "openai", "claude_api"]
    );
    assert_eq!(after[1]["enabled"], false);

    // The queue reads the same order, without the provider turned off.
    assert_the_queue_follows_the_new_order(pool).await?;

    // A skill that asked for work shows as ready, even while it is off.
    jobs::mark_skill_seen(pool).await?;
    let (_, seen, _) = app
        .call("GET", "/api/ai/providers", Some(&teacher), None)
        .await?;
    assert_eq!(
        seen[1],
        json!({ "name": "claude_code", "enabled": false, "configured": true, "ready": true,
                "seen_seconds_ago": 0 })
    );
    app.stop().await
}

#[tokio::test]
async fn the_order_names_every_provider_once_and_only_a_teacher_sets_it() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let student = app.login("student").await?;
    let every = |first: &str| {
        json!([
            { "name": first, "enabled": true },
            { "name": "openai", "enabled": true },
            { "name": "claude_api", "enabled": true },
            { "name": "gemini", "enabled": true },
        ])
    };

    for (cookie, expected) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(student.as_str()), StatusCode::FORBIDDEN),
    ] {
        let (status, _, _) = app.call("GET", "/api/ai/providers", cookie, None).await?;
        assert_eq!(status, expected);
        let reorder = Some(every("claude_code"));
        let (status, _, _) = app
            .call("PUT", "/api/ai/providers", cookie, reorder)
            .await?;
        assert_eq!(status, expected);
    }

    let three = json!([
        { "name": "openai", "enabled": true },
        { "name": "claude_api", "enabled": true },
        { "name": "gemini", "enabled": true },
    ]);
    for wrong in [every("openai"), every("mistral"), three, json!([])] {
        // An unknown name is refused by the JSON extractor in plain text.
        let request = Request::put("/api/ai/providers")
            .header(header::COOKIE, &teacher)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(wrong.to_string()))?;
        let status = app.send(request).await?.status();
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{wrong}");
    }

    let (_, unchanged, _) = app
        .call("GET", "/api/ai/providers", Some(&teacher), None)
        .await?;
    assert_eq!(
        names_of(&unchanged),
        ["claude_code", "openai", "claude_api", "gemini"]
    );
    app.stop().await
}

#[tokio::test]
async fn a_provider_without_its_key_cannot_be_turned_on() -> Result<(), db::Error> {
    // No API has its key; every provider is on in the database, as the app
    // starts.
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let off = |name: &str| {
        json!({ "name": name, "enabled": false, "configured": false, "ready": false,
                "seen_seconds_ago": null })
    };

    let (_, before, _) = app
        .call("GET", "/api/ai/providers", Some(&teacher), None)
        .await?;
    assert_eq!(before[0]["enabled"], true);
    assert_eq!(before[0]["configured"], true);
    for (index, name) in [(1, "openai"), (2, "claude_api"), (3, "gemini")] {
        assert_eq!(before[index], off(name));
    }

    let with_openai = json!([
        { "name": "claude_code", "enabled": true },
        { "name": "openai", "enabled": true },
        { "name": "claude_api", "enabled": false },
        { "name": "gemini", "enabled": false },
    ]);
    let (status, refused, _) = app
        .call(
            "PUT",
            "/api/ai/providers",
            Some(&teacher),
            Some(with_openai),
        )
        .await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused["reason"],
        "openai has no key or model in the server's environment, so it cannot be turned on"
    );

    let (status, after, _) = app
        .call(
            "PUT",
            "/api/ai/providers",
            Some(&teacher),
            Some(json!([
                { "name": "gemini", "enabled": false },
                { "name": "claude_code", "enabled": true },
                { "name": "openai", "enabled": false },
                { "name": "claude_api", "enabled": false },
            ])),
        )
        .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after[0], off("gemini"));
    assert_eq!(after[1]["enabled"], true);
    app.stop().await
}
