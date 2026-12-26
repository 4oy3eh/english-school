//! The app's own worker: gives the queued jobs to the API providers whose
//! turn it is, and fails the jobs whose lease ran out. The jobs of a
//! Claude Code skill wait for it to ask (`skill`).

use std::{sync::Arc, time::Duration};

use sqlx::PgPool;

use super::{
    Ai,
    jobs::{APP_LEASE, Finish, claim, complete, expire_leases, fail, load_order},
    provider::{Failure, Provider, ProviderName},
};
use crate::db;

/// How often the worker looks for jobs.
pub const WORK_EVERY: Duration = Duration::from_secs(5);

/// Whether one of `providers` is `name` and can take a job now.
pub fn is_available(providers: &[Arc<dyn Provider>], name: ProviderName) -> bool {
    providers
        .iter()
        .any(|provider| provider.name() == name && provider.is_available())
}

/// Gives every job whose turn it is to one of `providers`, one job at a
/// time, until none is left for them; how many calls it made.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn run_once(pool: &PgPool, providers: &[Arc<dyn Provider>]) -> Result<usize, db::Error> {
    let available = |name: ProviderName| is_available(providers, name);
    let mut calls = 0;
    loop {
        let order = load_order(pool, available).await?;
        let mut took = false;
        for name in &order {
            let Some(provider) = providers.iter().find(|provider| provider.name() == *name) else {
                continue;
            };
            if let Some(job) = claim(pool, *name, &order, APP_LEASE).await? {
                took = true;
                calls += 1;
                match provider.run(&job).await {
                    Ok(reply) => {
                        if let Finish::Refused(reason) =
                            complete(pool, job.id, *name, &reply).await?
                        {
                            let failure = Failure {
                                model_id: Some(reply.model_id),
                                message: format!("the result was refused: {reason}"),
                            };
                            fail(pool, job.id, *name, &failure, available).await?;
                        }
                    }
                    Err(failure) => {
                        fail(pool, job.id, *name, &failure, available).await?;
                    }
                }
            }
        }
        if !took {
            return Ok(calls);
        }
    }
}

/// Every [`WORK_EVERY`] for as long as the server runs: fails the jobs
/// whose lease ran out, then gives the waiting jobs to the API providers
/// of `ai`. A failed round is logged and the next one tries again.
pub async fn work_forever(pool: PgPool, ai: Arc<Ai>) {
    let mut ticks = tokio::time::interval(WORK_EVERY);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        if let Err(error) = expire_leases(&pool, |name: ProviderName| ai.is_available(name)).await {
            tracing::error!(%error, "AI: expiring the leases failed");
        }
        if let Err(error) = run_once(&pool, &ai.providers).await {
            tracing::error!(%error, "AI: the worker's round failed");
        }
    }
}
