//! Writing one dump: `pg_dump -Fc` from a snapshot exported by a
//! repeatable-read transaction, which also counts the rows of every table,
//! so the info file describes exactly what the dump holds.

use std::{collections::BTreeMap, fmt::Write as _, io::Read, path::Path, time::Duration};

use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use super::{DUMP, INFO, Info, Kind, Listed, PARTIAL, Target, iso, stem_of};
use crate::db::{Error, MIGRATOR};

/// Limit for one `pg_dump` or `pg_restore` run; the tool is killed past it.
pub(super) const TOOL_TIMEOUT: Duration = Duration::from_mins(10);

/// The table of `tower-sessions-sqlx-store`: its rows are logins that a
/// restore must not bring back, so dumps leave its data out.
const SESSIONS_TABLE: &str = "tower_sessions.session";

/// The longest end of a tool's stderr kept in an error.
const STDERR_TAIL: usize = 2000;

/// What the snapshot of a dump holds besides the data.
struct Snapshot {
    lsn: String,
    postgres: String,
    migration: Option<i64>,
    row_counts: BTreeMap<String, i64>,
}

/// Dumps the database of `target` through `pool` into `dir` as a dump of
/// `kind`: `<stem>.dump.partial`, then its info file, then the dump gets
/// its name.
pub(super) async fn write(
    dir: &Path,
    target: &Target,
    pool: &PgPool,
    kind: Kind,
) -> Result<Listed, Error> {
    let created = OffsetDateTime::now_utc().replace_nanosecond(0)?;
    let stem = stem_of(created, kind);
    let partial = dir.join(format!("{stem}{DUMP}{PARTIAL}"));
    let mut transaction = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .await?;
    let snapshot_id = sqlx::query_scalar!(r#"SELECT pg_export_snapshot() AS "id!""#)
        .fetch_one(&mut *transaction)
        .await?;
    let snapshot = read_snapshot(&mut transaction).await?;
    run_pg_dump(target, &snapshot_id, &partial).await?;
    transaction.commit().await?;

    let (bytes, sha256) = checksum(&partial).await?;
    let info = Info {
        kind: kind.label(),
        created_at: iso(created),
        bytes,
        sha256,
        migration: snapshot.migration,
        postgres: snapshot.postgres,
        wal_lsn: snapshot.lsn,
        row_counts: snapshot.row_counts,
    };
    tokio::fs::write(
        dir.join(format!("{stem}{INFO}")),
        serde_json::to_vec_pretty(&info)?,
    )
    .await?;
    let path = dir.join(format!("{stem}{DUMP}"));
    tokio::fs::rename(&partial, &path).await?;
    Ok(Listed {
        path,
        stem,
        kind,
        created,
        info: Some(info),
    })
}

/// The WAL position, the server version, the last migration and the row
/// counts, in the transaction's snapshot.
async fn read_snapshot(connection: &mut PgConnection) -> Result<Snapshot, Error> {
    let lsn = sqlx::query_scalar!(r#"SELECT pg_current_wal_lsn()::text AS "lsn!""#)
        .fetch_one(&mut *connection)
        .await?;
    let postgres = sqlx::query_scalar!(r#"SELECT current_setting('server_version') AS "v!""#)
        .fetch_one(&mut *connection)
        .await?;
    let migration = applied_migrations(&mut *connection)
        .await?
        .and_then(|applied| applied.last().map(|(version, _)| *version));
    let row_counts = row_counts(&mut *connection).await?;
    Ok(Snapshot {
        lsn,
        postgres,
        migration,
        row_counts,
    })
}

/// Rows of every table of the database (`schema.table`), the sessions table
/// aside, counted exactly in one statement.
///
/// # Errors
///
/// Fails when the query fails.
pub async fn row_counts(connection: &mut PgConnection) -> Result<BTreeMap<String, i64>, Error> {
    let rows = sqlx::query!(
        r#"SELECT n.nspname || '.' || c.relname AS "table!",
                  (xpath('/row/n/text()', query_to_xml(
                      format('SELECT count(*) AS n FROM %I.%I', n.nspname, c.relname),
                      false, true, '')))[1]::text::bigint AS "rows!"
           FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
           WHERE c.relkind = 'r'
             AND n.nspname NOT IN ('pg_catalog', 'information_schema')
             AND n.nspname NOT LIKE 'pg\_toast%'
             AND n.nspname || '.' || c.relname <> $1"#,
        SESSIONS_TABLE
    )
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(|row| (row.table, row.rows)).collect())
}

/// The applied migrations (version and checksum, in order); `None` when the
/// database has no migrations table.
pub(super) async fn applied_migrations(
    connection: &mut PgConnection,
) -> Result<Option<Vec<(i64, Vec<u8>)>>, Error> {
    let exists = sqlx::query_scalar!(
        r#"SELECT to_regclass('public._sqlx_migrations') IS NOT NULL AS "exists!""#
    )
    .fetch_one(&mut *connection)
    .await?;
    if !exists {
        return Ok(None);
    }
    let rows = sqlx::query!(
        "SELECT version, checksum FROM _sqlx_migrations WHERE success ORDER BY version"
    )
    .fetch_all(connection)
    .await?;
    Ok(Some(
        rows.into_iter()
            .map(|row| (row.version, row.checksum))
            .collect(),
    ))
}

/// The first migration of this app the database has not applied, when it
/// has applied some: a fresh database needs no dump before its first.
pub(super) async fn first_pending_migration(pool: &PgPool) -> Result<Option<i64>, Error> {
    let mut connection = pool.acquire().await?;
    let Some(applied) = applied_migrations(&mut connection).await? else {
        return Ok(None);
    };
    if applied.is_empty() {
        return Ok(None);
    }
    Ok(MIGRATOR
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration())
        .map(|migration| migration.version)
        .find(|version| !applied.iter().any(|(done, _)| done == version)))
}

/// Runs `pg_dump -Fc` from the exported snapshot `snapshot_id` into `file`.
async fn run_pg_dump(target: &Target, snapshot_id: &str, file: &Path) -> Result<(), Error> {
    let output = std::fs::File::create(file)?;
    let mut command = target.command("pg_dump", target.database());
    command
        .arg("--format=custom")
        .arg("--no-owner")
        .arg("--no-privileges")
        .arg("--no-password")
        .arg(format!("--exclude-table-data={SESSIONS_TABLE}"))
        .arg(format!("--snapshot={snapshot_id}"))
        .stdout(output);
    run_tool("pg_dump", command).await
}

/// Runs a Postgres tool to its end within [`TOOL_TIMEOUT`]; a failure
/// carries the end of its stderr.
pub(super) async fn run_tool(
    name: &str,
    mut command: tokio::process::Command,
) -> Result<(), Error> {
    let child = command
        .spawn()
        .map_err(|error| format!("{name} did not start: {error}"))?;
    let output = tokio::time::timeout(TOOL_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| {
            format!(
                "{name} took longer than {} minutes",
                TOOL_TIMEOUT.as_secs() / 60
            )
        })??;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stderr = stderr.trim();
    let tail = stderr
        .char_indices()
        .rev()
        .nth(STDERR_TAIL)
        .map_or(stderr, |(start, _)| &stderr[start..]);
    Err(format!("{name} failed ({}): {tail}", output.status).into())
}

/// Size and SHA-256 (lowercase hex) of `file`, read on a blocking thread.
pub(super) async fn checksum(file: &Path) -> Result<(u64, String), Error> {
    let file = file.to_owned();
    tokio::task::spawn_blocking(move || -> Result<(u64, String), Error> {
        let mut reader = std::fs::File::open(file)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0_u8; 64 * 1024];
        let mut bytes: u64 = 0;
        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(buffer.get(..read).unwrap_or_default());
            bytes += u64::try_from(read)?;
        }
        let hex = hasher
            .finalize()
            .iter()
            .fold(String::with_capacity(64), |mut hex, byte| {
                // Writing to a String cannot fail.
                let _ = write!(hex, "{byte:02x}");
                hex
            });
        Ok((bytes, hex))
    })
    .await?
}
