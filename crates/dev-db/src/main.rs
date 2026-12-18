//! `dev-db -- <command>...`: starts a throwaway embedded Postgres, applies the
//! server's migrations, runs the command with `DATABASE_URL` pointing at it,
//! then stops the server and exits with the command's status.
//!
//! It exists for `cargo sqlx prepare`, which needs a live database. It does
//! not use the `server` crate on purpose: that crate's queries only compile
//! with offline data, and producing that data is this tool's job.

use std::{path::Path, process::ExitCode, time::Duration};

use postgresql_embedded::{PostgreSQL, SettingsBuilder, V18};
use sqlx::{PgPool, migrate::Migrator};

/// Error type of the tool: every failure ends it with a message.
type Error = Box<dyn std::error::Error + Send + Sync>;

/// Database the command gets in `DATABASE_URL`.
const DATABASE_NAME: &str = "english_school";

/// Limit for one `initdb`/`pg_ctl` call; the crate's 5 s default is too short
/// for `initdb` on Windows.
const COMMAND_TIMEOUT: Duration = Duration::from_mins(1);

/// Migrations of the server, read at run time.
const MIGRATIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../server/migrations");

#[tokio::main]
async fn main() -> Result<ExitCode, Error> {
    let mut args = std::env::args().skip(1);
    let program = args.next().ok_or("usage: dev-db <command> [args...]")?;

    let settings = SettingsBuilder::new()
        .version(V18.clone())
        .timeout(Some(COMMAND_TIMEOUT))
        .build();
    let mut server = PostgreSQL::new(settings);
    server.setup().await?;
    server.start().await?;
    server.create_database(DATABASE_NAME).await?;
    let url = server.settings().url(DATABASE_NAME);

    let pool = PgPool::connect(&url).await?;
    Migrator::new(Path::new(MIGRATIONS))
        .await?
        .run(&pool)
        .await?;
    pool.close().await;

    let status = tokio::process::Command::new(program)
        .args(args)
        .env("DATABASE_URL", &url)
        .status()
        .await;
    server.stop().await?;

    let code = status?.code().and_then(|code| u8::try_from(code).ok());
    Ok(code.map_or(ExitCode::FAILURE, ExitCode::from))
}
