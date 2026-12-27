//! `restore <file>`: replaces the application database by a dump, with the
//! server stopped. The dump is restored into a database of its own and
//! checked before anything changes; the database it replaces is dumped
//! first and kept under another name.

use std::{collections::BTreeMap, path::Path};

use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use time::OffsetDateTime;

use super::{
    Backups, Info, Kind, Target,
    dump::{applied_migrations, checksum, row_counts, run_tool},
    stamp,
};
use crate::{
    db::{Database, Error, MIGRATOR},
    exams::ASSETS_DIR,
};

/// What a restore did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// Name the replaced database is kept under.
    pub replaced: String,
    /// The last migration of the restored database; newer ones run at the
    /// next start.
    pub migration: i64,
    /// Tables and rows of the restored database, sessions aside.
    pub tables: usize,
    /// Rows in all those tables.
    pub rows: i64,
    /// Whether the row counts were compared with the dump's info file (a
    /// dump made elsewhere has none).
    pub counts_checked: bool,
    /// The exam files' id sequence after a move past the files on disk;
    /// `None` when it needed no move.
    pub asset_sequence: Option<i64>,
}

/// Replaces the database of `database` by the dump `file`; the server must
/// be stopped (`data_dir` is its data directory). Closes the pool of
/// `database`.
///
/// Refuses, changing nothing, a dump whose info file does not match it, a
/// dump of migrations this app does not have, or one that does not
/// restore cleanly. Then dumps the current database (`before-restore`),
/// renames it to `<name>_replaced_<time>`, gives the restored one its name
/// and moves the exam files' id sequence past the files on disk.
///
/// # Errors
///
/// Fails on a refused dump or when a step fails; the error says which.
pub async fn restore(database: &Database, data_dir: &Path, file: &Path) -> Result<Restored, Error> {
    let target = Target::of(database)
        .ok_or("restore needs the Postgres tools: set PG_BIN_DIR with DATABASE_URL")?;
    let info = read_info(file).await?;
    if info.is_none() {
        tracing::info!(
            "the dump has no info file (made elsewhere): its checksum and row counts are not checked"
        );
    }
    dump_current(&target, data_dir).await?;
    database.pool().close().await;

    let current = target.database().to_owned();
    let restoring = format!("{current}_restoring");
    let mut admin =
        PgConnection::connect_with(&target.options.clone().database("postgres")).await?;
    let loaded = load(&target, &mut admin, &restoring, file).await;
    let checked = match loaded {
        Ok(()) => check(&target, &restoring, info.as_ref()).await,
        Err(error) => Err(error),
    };
    let (migration, row_counts) = match checked {
        Ok(checked) => checked,
        Err(error) => {
            execute(
                &mut admin,
                &format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", quote(&restoring)),
            )
            .await?;
            return Err(error);
        }
    };
    let replaced = format!(
        "{current}_replaced_{}",
        stamp(OffsetDateTime::now_utc()).to_lowercase()
    );
    swap(&mut admin, &current, &restoring, &replaced).await?;
    admin.close().await?;
    let asset_sequence = move_asset_sequence(&target, &data_dir.join(ASSETS_DIR)).await?;
    Ok(Restored {
        replaced,
        migration,
        tables: row_counts.len(),
        rows: row_counts.values().sum(),
        counts_checked: info.is_some(),
        asset_sequence,
    })
}

/// Dumps the current database (`before-restore`) through a pool of its
/// own, so a restore works after another closed the caller's pool.
async fn dump_current(target: &Target, data_dir: &Path) -> Result<(), Error> {
    let backups = Backups::open(data_dir, target.clone())?;
    let pool = PgPool::connect_with(target.options.clone()).await?;
    let dumped = backups.dump(&pool, Kind::BeforeRestore).await;
    pool.close().await;
    dumped.map(drop)
}

/// The info file next to `file` (`<name>.json`), checked against it:
/// size, SHA-256 and a migration this app has. `None` without one.
async fn read_info(file: &Path) -> Result<Option<Info>, Error> {
    let json = match tokio::fs::read(file.with_extension("json")).await {
        Ok(json) => json,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let info: Info = serde_json::from_slice(&json)?;
    let (bytes, sha256) = checksum(file).await?;
    if bytes != info.bytes || sha256 != info.sha256 {
        return Err(format!(
            "the dump does not match its info file ({bytes} bytes, expected {}): it is damaged or not the same dump",
            info.bytes
        )
        .into());
    }
    if info.migration > latest_migration() {
        return Err(newer_than_app(info.migration.unwrap_or_default()));
    }
    Ok(Some(info))
}

/// Creates the database `restoring` anew and restores `file` into it.
async fn load(
    target: &Target,
    admin: &mut PgConnection,
    restoring: &str,
    file: &Path,
) -> Result<(), Error> {
    execute(
        admin,
        &format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", quote(restoring)),
    )
    .await?;
    execute(admin, &format!("CREATE DATABASE {}", quote(restoring))).await?;
    let mut command = target.command("pg_restore", restoring);
    command
        .arg("--exit-on-error")
        .arg("--no-owner")
        .arg("--no-privileges")
        .arg("--no-password")
        .arg(format!("--dbname={restoring}"))
        // The file comes as stdin: no path in the arguments, whatever
        // characters the user's folder has.
        .stdin(std::fs::File::open(file)?);
    run_tool("pg_restore", command).await
}

/// Checks the restored database `name`: every applied migration is one of
/// this app's, unchanged, and the row counts match the info file when there
/// is one. The last migration and the row counts.
async fn check(
    target: &Target,
    name: &str,
    info: Option<&Info>,
) -> Result<(i64, BTreeMap<String, i64>), Error> {
    let mut connection = PgConnection::connect_with(&target.options.clone().database(name)).await?;
    let applied = applied_migrations(&mut connection)
        .await?
        .ok_or("the dump is not a database of this app: it has no migrations table")?;
    for (version, checksum) in &applied {
        let known = MIGRATOR.iter().find(|migration| {
            migration.version == *version && !migration.migration_type.is_down_migration()
        });
        match known {
            None => return Err(newer_than_app(*version)),
            Some(migration) if migration.checksum.as_ref() != checksum.as_slice() => {
                return Err(
                    format!("migration {version} in the dump differs from this app's").into(),
                );
            }
            Some(_) => {}
        }
    }
    let migration = applied
        .last()
        .map(|(version, _)| *version)
        .ok_or("the dump has no applied migration")?;
    let counts = row_counts(&mut connection).await?;
    connection.close().await?;
    if let Some(info) = info {
        compare_counts(&info.row_counts, &counts)?;
    }
    Ok((migration, counts))
}

/// Fails at the first table whose restored rows differ from the dump's.
fn compare_counts(
    expected: &BTreeMap<String, i64>,
    restored: &BTreeMap<String, i64>,
) -> Result<(), Error> {
    if expected == restored {
        return Ok(());
    }
    let tables = expected.keys().chain(restored.keys());
    for table in tables {
        let (want, got) = (expected.get(table), restored.get(table));
        if want != got {
            return Err(format!(
                "table {table}: {} rows restored, the dump had {}",
                got.map_or("no".to_owned(), ToString::to_string),
                want.map_or("none".to_owned(), ToString::to_string)
            )
            .into());
        }
    }
    Ok(())
}

/// Renames `current` to `replaced` (when it exists) and `restoring` to
/// `current`, after closing what is still connected to them.
async fn swap(
    admin: &mut PgConnection,
    current: &str,
    restoring: &str,
    replaced: &str,
) -> Result<(), Error> {
    sqlx::query!(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
         WHERE datname IN ($1, $2) AND pid <> pg_backend_pid()",
        current,
        restoring
    )
    .fetch_all(&mut *admin)
    .await?;
    let exists = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1) AS "exists!""#,
        current
    )
    .fetch_one(&mut *admin)
    .await?;
    if exists {
        execute(
            admin,
            &format!(
                "ALTER DATABASE {} RENAME TO {}",
                quote(current),
                quote(replaced)
            ),
        )
        .await?;
    }
    execute(
        admin,
        &format!(
            "ALTER DATABASE {} RENAME TO {}",
            quote(restoring),
            quote(current)
        ),
    )
    .await
}

/// Moves `exam_assets_id_seq` past the highest exam file id in
/// `assets_dir`, so a new file never takes the name of one on disk (an
/// older dump knows fewer files). The new value, when it moved.
async fn move_asset_sequence(target: &Target, assets_dir: &Path) -> Result<Option<i64>, Error> {
    let highest = highest_asset_id(assets_dir)?;
    if highest == 0 {
        return Ok(None);
    }
    let mut connection = PgConnection::connect_with(&target.options).await?;
    let moved = sqlx::query_scalar!(
        r#"SELECT setval('exam_assets_id_seq', $1) AS "value!"
           FROM exam_assets_id_seq
           WHERE $1 > CASE WHEN is_called THEN last_value ELSE last_value - 1 END"#,
        highest
    )
    .fetch_optional(&mut connection)
    .await?;
    connection.close().await?;
    Ok(moved)
}

/// The highest id among the exam files (`<id>.<extension>`) in `dir`; 0
/// when there are none or no folder.
fn highest_asset_id(dir: &Path) -> Result<i64, Error> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error.into()),
    };
    let mut highest = 0;
    for entry in entries {
        let path = entry?.path();
        let id = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| stem.parse::<i64>().ok());
        if let Some(id) = id {
            highest = highest.max(id);
        }
    }
    Ok(highest)
}

/// The newest migration of this app.
fn latest_migration() -> Option<i64> {
    MIGRATOR.iter().map(|migration| migration.version).max()
}

/// The refusal of a dump made by a newer app.
fn newer_than_app(version: i64) -> Error {
    format!("the dump has migration {version}, which this app does not have: restore it with a newer app").into()
}

/// `name` as a quoted SQL identifier.
fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Runs one statement that cannot take parameters (database names).
async fn execute(connection: &mut PgConnection, statement: &str) -> Result<(), Error> {
    // Names come from the configuration and from digits, quoted above.
    sqlx::raw_sql(AssertSqlSafe(statement.to_owned()))
        .execute(connection)
        .await?;
    Ok(())
}
