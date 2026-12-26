//! The hourly schedule: a loop that wakes every few minutes and dumps when
//! the newest good dump is over an hour old by the wall clock and the
//! database changed since (its WAL position moved). Wall-clock times are
//! compared on every wake, so a PC that slept catches up at once.

use std::{sync::Arc, time::Duration};

use sqlx::PgPool;
use time::OffsetDateTime;

use super::{Backups, Kind, list};
use crate::db::Error;

/// Wait after the start before the first check: the start is not slowed,
/// and a PC that was off gets its dump soon.
const FIRST_CHECK: Duration = Duration::from_mins(1);

/// Wait between two checks.
const CHECK_EVERY: Duration = Duration::from_mins(5);

/// Age of the newest dump past which a new one is due.
const DUE_AFTER: time::Duration = time::Duration::HOUR;

/// Checks every [`CHECK_EVERY`] whether a dump is due and makes it; never
/// returns. A failed check is logged and recorded; the loop goes on.
pub async fn run_forever(backups: Arc<Backups>, pool: PgPool) {
    tokio::time::sleep(FIRST_CHECK).await;
    loop {
        match due(&backups, &pool).await {
            // Logged and recorded by `dump`.
            Ok(true) => drop(backups.dump(&pool, Kind::Hourly).await),
            Ok(false) => {}
            Err(error) => {
                backups.record_failure(Kind::Hourly, &error);
                tracing::error!(%error, "backup check failed");
            }
        }
        tokio::time::sleep(CHECK_EVERY).await;
    }
}

/// Whether a dump is due: none is good yet, or the newest good one is over
/// [`DUE_AFTER`] old and the WAL position moved since it.
async fn due(backups: &Backups, pool: &PgPool) -> Result<bool, Error> {
    let newest = list(backups.dir())?
        .into_iter()
        .filter_map(|dump| dump.info.map(|info| (dump.created, info)))
        .max_by_key(|(created, _)| *created);
    let Some((created, info)) = newest else {
        return Ok(true);
    };
    if OffsetDateTime::now_utc() - created < DUE_AFTER {
        return Ok(false);
    }
    let lsn = sqlx::query_scalar!(r#"SELECT pg_current_wal_lsn()::text AS "lsn!""#)
        .fetch_one(pool)
        .await?;
    Ok(lsn != info.wal_lsn)
}
