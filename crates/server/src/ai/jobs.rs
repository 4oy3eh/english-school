//! AI jobs in Postgres: queued, taken by one provider at a time with a
//! lease, finished once, and passed to the next provider on a failure.
//!
//! A job is taken in one statement (`UPDATE … WHERE id = (SELECT … FOR
//! UPDATE SKIP LOCKED)`), so two workers never take the same one. Every
//! result and every failure is written as an `ai_calls` row, in the same
//! transaction that finishes the job, and logged.

use std::time::Duration;

use serde_json::Value;
use sqlx::{PgConnection, PgPool};

use super::{
    kinds,
    provider::{Failure, ProviderName, ProviderRow, Reply, available_order, can_be_on},
};
use crate::db;

/// How long an API provider holds a job before it counts as failed.
pub const APP_LEASE: Duration = Duration::from_mins(10);

/// How long a Claude Code skill holds a job: it works in a context window
/// and may do a long job slowly.
pub const SKILL_LEASE: Duration = Duration::from_mins(15);

/// How long a Claude Code skill counts as available after it last asked
/// for work: as long as it may hold a job, so its other jobs wait for it
/// while it works on one.
pub const SKILL_PRESENT_FOR: Duration = SKILL_LEASE;

/// Longest model id a provider may report, in characters (as `ai_calls`
/// allows).
pub const MAX_MODEL_ID: usize = 200;

/// Longest failure message a skill may send, in characters.
pub const MAX_ERROR: usize = 2000;

/// How many failed calls a job takes before it ends as `failed`, even when
/// a provider that has not failed on it is still on. A provider never gets
/// a job again once it failed on it, so this only cuts the fall through
/// short: each failure is a paid call or a lease of up to 15 minutes, and a
/// job that three providers could not do needs the teacher, not a fourth.
pub const MAX_FAILURES: i64 = 3;

/// The failure written when a lease runs out.
pub const LEASE_RAN_OUT: &str = "the provider did not finish the job before its lease ran out";

/// A job as a provider gets it.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// Its id.
    pub id: i64,
    /// What to do (`writing.grade`, …).
    pub kind: String,
    /// The input, in the shape its kind defines.
    pub input: Value,
}

/// Whether a result or a failure was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finish {
    /// Written, with the call's latency.
    Recorded {
        /// From taking the job to now, in milliseconds.
        latency_ms: i64,
    },
    /// The provider does not hold the job (unknown, finished, or its lease
    /// ran out and the job went on): nothing was written.
    NotHeld,
    /// The result does not have the shape its kind needs, for this reason:
    /// nothing was written and the provider still holds the job.
    Refused(String),
}

/// Queues a job of `kind` with `input` through `executor` (a pool, or the
/// transaction the job belongs to); its id.
///
/// # Errors
///
/// Fails when the database fails or `kind` is not a lowercase name of up
/// to 64 letters, digits, dots and underscores.
pub async fn enqueue(
    executor: impl sqlx::PgExecutor<'_>,
    kind: &str,
    input: &Value,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        "INSERT INTO ai_jobs (kind, input) VALUES ($1, $2) RETURNING id",
        kind,
        input
    )
    .fetch_one(executor)
    .await
}

/// Notes that a Claude Code skill asked for work now.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn mark_skill_seen(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query!("UPDATE ai_providers SET seen_at = clock_timestamp() WHERE name = 'claude_code'")
        .execute(pool)
        .await?;
    Ok(())
}

/// The providers a job may go to now, first one first: the enabled ones in
/// the teacher's order, Claude Code while a skill came by within
/// [`SKILL_PRESENT_FOR`], an API when `api_available` says so.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn load_order(
    pool: &PgPool,
    api_available: impl Fn(ProviderName) -> bool,
) -> Result<Vec<ProviderName>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT name, enabled,
                  coalesce(seen_at > clock_timestamp() - make_interval(secs => $1), false)
                      AS "seen!"
           FROM ai_providers ORDER BY priority"#,
        SKILL_PRESENT_FOR.as_secs_f64()
    )
    .fetch_all(pool)
    .await?;
    let mut skill_seen = false;
    let rows: Vec<ProviderRow> = rows
        .into_iter()
        .filter_map(|row| {
            let name = ProviderName::parse(&row.name)?;
            skill_seen |= name == ProviderName::ClaudeCode && row.seen;
            Some(ProviderRow {
                name,
                enabled: row.enabled,
            })
        })
        .collect();
    Ok(available_order(&rows, |name| match name {
        ProviderName::ClaudeCode => skill_seen,
        _ => api_available(name),
    }))
}

/// Takes the oldest pending job whose turn it is for `provider`: the first
/// provider of `order` the job has not failed on. It holds the job for
/// `lease`.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn claim(
    pool: &PgPool,
    provider: ProviderName,
    order: &[ProviderName],
    lease: Duration,
) -> Result<Option<Job>, sqlx::Error> {
    if !order.contains(&provider) {
        return Ok(None);
    }
    let names: Vec<&str> = order.iter().map(|name| name.as_str()).collect();
    let job = sqlx::query_as!(
        Job,
        r#"UPDATE ai_jobs
           SET status = 'running', provider = $1, claimed_at = clock_timestamp(),
               lease_until = clock_timestamp() + make_interval(secs => $3)
           WHERE id = (
               SELECT j.id FROM ai_jobs j
               WHERE j.status = 'pending'
                 AND (SELECT o.name
                      FROM unnest($2::text[]) WITH ORDINALITY AS o (name, place)
                      WHERE NOT EXISTS (
                          SELECT 1 FROM ai_calls c
                          WHERE c.job_id = j.id AND c.provider = o.name
                            AND c.outcome = 'failed')
                      ORDER BY o.place
                      LIMIT 1) = $1
               ORDER BY j.id
               LIMIT 1
               FOR UPDATE SKIP LOCKED)
           RETURNING id, kind, input"#,
        provider.as_str(),
        &names as &[&str],
        lease.as_secs_f64()
    )
    .fetch_optional(pool)
    .await?;
    if let Some(job) = &job {
        tracing::info!(
            job = job.id,
            kind = job.kind,
            provider = provider.as_str(),
            "AI job taken"
        );
    }
    Ok(job)
}

/// Writes `reply` as the result of job `id`, which `provider` holds, and
/// the call's log row, once the job's kind accepts it (`kinds::accept`);
/// then the kind passes it on in the same transaction (`kinds::done`).
///
/// # Errors
///
/// Fails when the database fails.
pub async fn complete(
    pool: &PgPool,
    id: i64,
    provider: ProviderName,
    reply: &Reply,
) -> Result<Finish, db::Error> {
    let mut transaction = pool.begin().await?;
    let Some((latency_ms, kind)) = held_latency(&mut transaction, id, provider).await? else {
        return Ok(Finish::NotHeld);
    };
    let result = match kinds::accept(&mut transaction, id, &kind, &reply.result).await? {
        Ok(result) => result,
        Err(reason) => {
            tracing::warn!(
                job = id,
                kind,
                provider = provider.as_str(),
                reason,
                "AI result refused"
            );
            return Ok(Finish::Refused(reason));
        }
    };
    let call = Call {
        id,
        provider,
        latency_ms,
    };
    record_done(&mut transaction, call, reply, &result).await?;
    kinds::done(&mut transaction, id, &kind).await?;
    transaction.commit().await?;
    tracing::info!(
        job = id,
        provider = provider.as_str(),
        model = reply.model_id,
        input_tokens = reply.input_tokens,
        output_tokens = reply.output_tokens,
        latency_ms,
        "AI call done"
    );
    Ok(Finish::Recorded { latency_ms })
}

/// A call of a provider on a job it holds.
#[derive(Clone, Copy)]
struct Call {
    /// The job.
    id: i64,
    /// The provider.
    provider: ProviderName,
    /// From taking the job to now, in milliseconds.
    latency_ms: i64,
}

/// Writes the log row of `call`, done with `reply`, and `result` as the
/// job's result.
async fn record_done(
    connection: &mut PgConnection,
    call: Call,
    reply: &Reply,
    result: &Value,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO ai_calls (job_id, provider, model_id, input_tokens, output_tokens,
                               latency_ms, outcome)
         VALUES ($1, $2, $3, $4, $5, $6, 'done')",
        call.id,
        call.provider.as_str(),
        reply.model_id,
        reply.input_tokens,
        reply.output_tokens,
        call.latency_ms
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "UPDATE ai_jobs
         SET status = 'done', result = $2, lease_until = NULL, finished_at = clock_timestamp()
         WHERE id = $1",
        call.id,
        result
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Writes `failure` of `provider` on job `id`, which it holds, and the
/// call's log row. The job goes back to the queue for the next provider
/// that is on and can be (`can_be_on`: an API when `api_available` says
/// its key and model are configured); it ends as `failed` with this error
/// once none is left or it failed [`MAX_FAILURES`] times.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn fail(
    pool: &PgPool,
    id: i64,
    provider: ProviderName,
    failure: &Failure,
    api_available: impl Fn(ProviderName) -> bool,
) -> Result<Finish, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let Some((latency_ms, _)) = held_latency(&mut transaction, id, provider).await? else {
        return Ok(Finish::NotHeld);
    };
    sqlx::query!(
        "INSERT INTO ai_calls (job_id, provider, model_id, latency_ms, outcome, error)
         VALUES ($1, $2, $3, $4, 'failed', $5)",
        id,
        provider.as_str(),
        failure.model_id,
        latency_ms,
        failure.message
    )
    .execute(&mut *transaction)
    .await?;
    let left: Vec<&str> = ProviderName::ALL
        .into_iter()
        .filter(|name| can_be_on(*name, &api_available))
        .map(ProviderName::as_str)
        .collect();
    let status = requeue_or_fail(&mut transaction, id, &failure.message, &left).await?;
    transaction.commit().await?;
    tracing::warn!(
        job = id,
        provider = provider.as_str(),
        model = failure.model_id,
        latency_ms,
        error = failure.message,
        status,
        "AI call failed"
    );
    Ok(Finish::Recorded { latency_ms })
}

/// Fails every running job whose lease ran out, as a failure of the
/// provider holding it ([`fail`], with `api_available`); how many.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn expire_leases(
    pool: &PgPool,
    api_available: impl Fn(ProviderName) -> bool,
) -> Result<usize, sqlx::Error> {
    let expired = sqlx::query!(
        r#"SELECT id, provider AS "provider!" FROM ai_jobs
           WHERE status = 'running' AND lease_until < clock_timestamp()
           ORDER BY id"#
    )
    .fetch_all(pool)
    .await?;
    let failure = Failure {
        model_id: None,
        message: LEASE_RAN_OUT.to_owned(),
    };
    let mut count = 0;
    for job in expired {
        let Some(provider) = ProviderName::parse(&job.provider) else {
            tracing::error!(
                job = job.id,
                provider = job.provider,
                "AI job of an unknown provider"
            );
            continue;
        };
        if fail(pool, job.id, provider, &failure, &api_available).await? != Finish::NotHeld {
            count += 1;
        }
    }
    Ok(count)
}

/// Locks job `id` when `provider` holds it; the time since it took it, in
/// milliseconds, and its kind.
async fn held_latency(
    connection: &mut PgConnection,
    id: i64,
    provider: ProviderName,
) -> Result<Option<(i64, String)>, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT greatest((extract(epoch FROM clock_timestamp() - claimed_at) * 1000)::bigint, 0)
               AS "latency_ms!", kind
           FROM ai_jobs
           WHERE id = $1 AND status = 'running' AND provider = $2
           FOR UPDATE"#,
        id,
        provider.as_str()
    )
    .fetch_optional(connection)
    .await?;
    Ok(row.map(|row| (row.latency_ms, row.kind)))
}

/// Puts job `id` back in the queue while it failed fewer than
/// [`MAX_FAILURES`] times and a provider of `left` (those that can be on)
/// is enabled and has not failed on it; else it ends as `failed` with
/// `error`, the last failure. The new status.
async fn requeue_or_fail(
    connection: &mut PgConnection,
    id: i64,
    error: &str,
    left: &[&str],
) -> Result<String, sqlx::Error> {
    sqlx::query_scalar!(
        "UPDATE ai_jobs j
         SET status = CASE WHEN o.again THEN 'pending' ELSE 'failed' END,
             error = CASE WHEN o.again THEN NULL ELSE $2 END,
             finished_at = CASE WHEN o.again THEN NULL ELSE clock_timestamp() END,
             lease_until = NULL
         FROM (SELECT (SELECT count(*) FROM ai_calls c
                       WHERE c.job_id = $1 AND c.outcome = 'failed') < $4
                  AND EXISTS (
                      SELECT 1 FROM ai_providers p
                      WHERE p.enabled AND p.name = ANY($3::text[]) AND NOT EXISTS (
                          SELECT 1 FROM ai_calls c
                          WHERE c.job_id = $1 AND c.provider = p.name
                            AND c.outcome = 'failed'))
               AS again) o
         WHERE j.id = $1
         RETURNING j.status",
        id,
        error,
        left as &[&str],
        MAX_FAILURES
    )
    .fetch_one(connection)
    .await
}
