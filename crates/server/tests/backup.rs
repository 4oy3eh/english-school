//! Integration tests of backups (step 6.1a): a database with a student, an
//! exam with its files and an attempt with answers and events is dumped,
//! and the dump restored into a fresh embedded server with an empty data
//! folder; a damaged dump and one of a newer app are refused and leave the
//! database as it was. Retention is unit-tested in
//! `src/backup/retention_tests.rs`.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;

use std::{collections::BTreeMap, path::Path};

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::{App, test_database::TestDatabase};
use serde_json::json;
use server::{
    backup::{self, Backups, Kind, Target},
    db::{self, Database},
    network::Network,
};
use sqlx::{Connection, PgConnection, PgPool};

/// The applied migrations as sqlx keeps them, the time each ran included.
type Migrations = Vec<(i64, String, Vec<u8>, String)>;

/// Fills `app` as a school would: the made-up exam with its files, a test,
/// the student's attempt with an answer, behaviour events, submitted.
async fn fill(app: &App) -> Result<(), db::Error> {
    let started = attempt_fixture::start(app).await?;
    attempt_fixture::save(app, &started, "The shop opens on ___.", "Monday", 1).await?;
    attempt_fixture::save(app, &started, "Write 25 words.", "A text of mine.", 1).await?;
    let events = json!({
        "page": "page-first",
        "events": [
            { "seq": 0, "kind": "page_load", "page_ms": 40, "device": "device-0001" },
            { "seq": 1, "kind": "hidden", "page_ms": 5000 },
            { "seq": 2, "kind": "visible", "page_ms": 9000 },
        ],
    });
    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/my/attempts/{}/events", started.attempt))
        .header(header::COOKIE, &started.student)
        .header(header::USER_AGENT, "Mozilla/5.0 (test runner)")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(events.to_string()))?;
    assert!(app.send(request).await?.status().is_success());
    let status = attempt_fixture::send(app, &started, "POST", "submit", None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(())
}

/// Row counts and migrations of the database `pool` connects to.
async fn contents(pool: &PgPool) -> Result<(BTreeMap<String, i64>, Migrations), db::Error> {
    let mut connection = pool.acquire().await?;
    let counts = backup::row_counts(&mut connection).await?;
    let migrations = sqlx::query_as(
        "SELECT version, description, checksum, installed_on::text
         FROM _sqlx_migrations ORDER BY version",
    )
    .fetch_all(&mut *connection)
    .await?;
    Ok((counts, migrations))
}

/// A new pool to the application database of `database` (a restore
/// closes the old one).
async fn reconnect(database: &Database) -> Result<PgPool, db::Error> {
    Ok(PgPool::connect_with((*database.pool().connect_options()).clone()).await?)
}

/// Dumps a filled database in `dir`; its row counts, migrations and the
/// dump file.
async fn filled_dump(
    dir: &Path,
) -> Result<(BTreeMap<String, i64>, Migrations, std::path::PathBuf), db::Error> {
    let app = App::start_on(TestDatabase::persistent(dir).await?, Network::default()).await?;
    fill(&app).await?;
    let database = app.database.database().ok_or("no embedded server")?;
    let backups = Backups::open(dir, Target::of(database).ok_or("no tools")?)?;
    let dump = backups.dump(app.database.pool(), Kind::Manual).await?;
    let (counts, migrations) = contents(app.database.pool()).await?;
    app.stop().await?;
    assert_eq!(
        dump.info.as_ref().map(|info| &info.row_counts),
        Some(&counts)
    );
    Ok((counts, migrations, dump.path))
}

/// One test, so its two embedded servers start one after the other: two
/// tests would start four at once, next to every other test's load.
#[tokio::test]
async fn a_dump_restores_into_an_empty_data_folder_and_a_bad_one_is_refused()
-> Result<(), db::Error> {
    let source = tempfile::tempdir()?;
    let (counts, migrations, dump) = filled_dump(source.path()).await?;
    for table in [
        "users",
        "exam_assets",
        "exam_attempts",
        "attempt_answers",
        "integrity_events",
    ] {
        let rows = counts
            .get(&format!("public.{table}"))
            .copied()
            .unwrap_or_default();
        assert!(rows > 0, "no rows in {table}");
    }

    let fresh = tempfile::tempdir()?;
    let assets = fresh.path().join("assets");
    std::fs::create_dir_all(&assets)?;
    std::fs::write(assets.join("1000.png"), b"a file of the replaced database")?;
    let database = Database::persistent(fresh.path()).await?;
    let restored = backup::restore(&database, fresh.path(), &dump).await?;
    assert!(restored.counts_checked);
    assert_eq!(restored.asset_sequence, Some(1000));

    let pool = reconnect(&database).await?;
    assert_eq!(contents(&pool).await?, (counts.clone(), migrations.clone()));
    db::migrate(&pool).await?;
    assert_eq!(
        contents(&pool).await?.1,
        migrations,
        "a migration ran again"
    );
    let next: i64 = sqlx::query_scalar("SELECT nextval('exam_assets_id_seq')")
        .fetch_one(&pool)
        .await?;
    assert_eq!(next, 1001);
    pool.close().await;

    refuse_bad_dumps(&database, fresh.path(), &dump).await?;
    database.stop().await?;
    Ok(())
}

/// A tampered dump, one of a newer app and a truncated one (no info file)
/// are refused, and `database` stays as it was with no `_restoring`
/// database left.
async fn refuse_bad_dumps(
    database: &Database,
    data_dir: &Path,
    dump: &Path,
) -> Result<(), db::Error> {
    let info = std::fs::read_to_string(dump.with_extension("json"))?;
    let bytes = std::fs::read(dump)?;
    let refused = tempfile::tempdir()?;
    let copy = |name: &str, dump: &[u8], info: Option<&str>| -> Result<_, db::Error> {
        let path = refused.path().join(format!("{name}.dump"));
        std::fs::write(&path, dump)?;
        if let Some(info) = info {
            std::fs::write(path.with_extension("json"), info)?;
        }
        Ok(path)
    };
    let mut tampered = bytes.clone();
    let middle = tampered.len() / 2;
    tampered[middle] ^= 0xff;
    let tampered = copy("tampered", &tampered, Some(&info))?;
    let truncated = copy("truncated", &bytes[..bytes.len() / 2], None)?;
    let newer = copy("newer", &bytes, Some(&fix_migration(&info)?))?;

    let before = contents(&reconnect(database).await?).await?;
    for (file, expected) in [
        (&tampered, "does not match its info file"),
        (&newer, "which this app does not have"),
        (&truncated, "pg_restore failed"),
    ] {
        let error = backup::restore(database, data_dir, file).await.err();
        let message = error.map_or_default(|error| error.to_string());
        assert!(message.contains(expected), "{}: {message}", file.display());
    }
    let pool = reconnect(database).await?;
    assert_eq!(contents(&pool).await?, before, "the database changed");
    let mut connection =
        PgConnection::connect_with(&(*pool.connect_options()).clone().database("postgres")).await?;
    let left: Vec<String> =
        sqlx::query_scalar("SELECT datname FROM pg_database WHERE datname LIKE '%restoring'")
            .fetch_all(&mut connection)
            .await?;
    assert_eq!(left, Vec::<String>::new());
    connection.close().await?;
    pool.close().await;
    Ok(())
}

/// The info file `json` with its migration set to 99999.
fn fix_migration(json: &str) -> Result<String, db::Error> {
    let mut info: serde_json::Value = serde_json::from_str(json)?;
    info["migration"] = json!(99_999);
    Ok(info.to_string())
}
