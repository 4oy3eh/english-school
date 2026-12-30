//! `dev-db -- <command>...`: starts a throwaway embedded Postgres, applies the
//! server's migrations, runs the command with `DATABASE_URL` pointing at it,
//! then stops the server, deletes its data and exits with the command's
//! status.
//!
//! It exists for `cargo sqlx prepare`, which needs a live database. It does
//! not use the `server` crate on purpose: that crate's queries only compile
//! with offline data, and producing that data is this tool's job.

mod runs;

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

use postgresql_embedded::{PostgreSQL, Settings, SettingsBuilder, V18};
use runs::Run;
use sqlx::{PgPool, migrate::Migrator};

/// Error type of the tool: every failure ends it with a message.
type Error = Box<dyn std::error::Error + Send + Sync>;

/// Database the command gets in `DATABASE_URL`.
const DATABASE_NAME: &str = "english_school";

/// Limit for one `initdb`/`pg_ctl` call, the same as the server's
/// (`crates/server/src/db.rs`). `initdb` is the slow one: about 6.5 s on a
/// quiet Windows PC against 0.4 s for a start, as it writes and syncs about
/// a thousand files that Windows Defender scans; next to the gate's tests,
/// end-to-end tests and builds it took more than the 1 minute this was. It
/// only bounds a hang.
const COMMAND_TIMEOUT: Duration = Duration::from_mins(3);

/// Migrations of the server, read at run time.
const MIGRATIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../server/migrations");

/// The folder of every run's database (`runs`): one known place, so a run
/// deletes what killed runs left, instead of a new `.tmp*` folder each time.
fn runs_dir() -> PathBuf {
    std::env::temp_dir().join("english-school-dev-db")
}

#[tokio::main]
async fn main() -> Result<ExitCode, Error> {
    let mut args = std::env::args_os().skip(1);
    let program = args.next().ok_or("usage: dev-db <command> [args...]")?;
    let run = Run::create(&runs_dir())?;
    let code = run_with_database(&run, program, args).await;
    let dir = run.dir().to_owned();
    if let Err(error) = run.remove() {
        warn(&format!(
            "{} is left, the next run deletes it: {error}",
            dir.display()
        ));
    }
    code
}

/// Starts the database of `run`, migrates it, runs `program` with `args` on
/// it and stops it; the program's exit code.
async fn run_with_database(
    run: &Run,
    program: OsString,
    args: impl Iterator<Item = OsString>,
) -> Result<ExitCode, Error> {
    let mut server = PostgreSQL::new(settings(run)?);
    server.setup().await?;
    remove_dead_runs(run, server.settings());
    server.start().await?;
    server.create_database(DATABASE_NAME).await?;
    let url = server.settings().url(DATABASE_NAME);

    let pool = PgPool::connect(&url).await?;
    Migrator::new(Path::new(MIGRATIONS))
        .await?
        .run(&pool)
        .await?;
    pool.close().await;

    let mut command = tokio::process::Command::new(program);
    command.args(args).env("DATABASE_URL", &url);
    for name in package_variables() {
        command.env_remove(name);
    }
    let status = command.status().await;
    server.stop().await?;

    let code = status?.code().and_then(|code| u8::try_from(code).ok());
    Ok(code.map_or(ExitCode::FAILURE, ExitCode::from))
}

/// A free TCP port on the loopback interface.
///
/// `postgresql_embedded` finds one by binding `0.0.0.0`, which makes Windows
/// Firewall ask whether `dev-db.exe` may accept network connections, once
/// for every new build path (each worktree has its own `target/`); binding
/// `127.0.0.1` does not.
fn free_local_port() -> Result<u16, Error> {
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}

/// The settings of the database of `run`, its data and password in the
/// run's folder, which `main` deletes.
///
/// `SettingsBuilder::new` creates two temporary folders and keeps them (a
/// data folder and one for the password file); the run has its own, so the
/// two are deleted, or each run would leave them in the temp folder.
fn settings(run: &Run) -> Result<Settings, Error> {
    let mut settings = SettingsBuilder::new()
        .version(V18.clone())
        .timeout(Some(COMMAND_TIMEOUT))
        .port(free_local_port()?)
        .temporary(false)
        .build();
    let unused = [
        Some(std::mem::replace(&mut settings.data_dir, run.data_dir())),
        std::mem::replace(&mut settings.password_file, run.password_file())
            .parent()
            .map(Path::to_owned),
    ];
    let temp = std::env::temp_dir();
    for dir in unused.into_iter().flatten() {
        if dir.starts_with(&temp) && dir.exists() {
            std::fs::remove_dir(dir)?;
        }
    }
    Ok(settings)
}

/// Deletes the folders of killed runs, stopping their Postgres with the
/// `pg_ctl` of `settings` (known once the server is set up); a failure is
/// reported, not returned: it is someone else's leftover, which the next run
/// tries again.
fn remove_dead_runs(run: &Run, settings: &Settings) {
    let pg_ctl = settings.binary_dir().join("pg_ctl");
    let stop = |data: &Path| {
        let output = std::process::Command::new(&pg_ctl)
            .args(["stop", "--mode=immediate", "--wait", "--pgdata"])
            .arg(data)
            .output()
            .map_err(|error| format!("{} did not run: {error}", pg_ctl.display()))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
        }
    };
    match run.remove_dead_runs(stop) {
        Ok(failures) => {
            for (dir, why) in failures {
                warn(&format!("{} of a killed run is left: {why}", dir.display()));
            }
        }
        Err(error) => warn(&format!(
            "the folders of killed runs were not read: {error}"
        )),
    }
}

/// Reports a problem that does not stop the tool.
#[allow(
    clippy::print_stderr,
    reason = "dev-db is a command-line tool: its warnings go to its stderr"
)]
fn warn(message: &str) {
    eprintln!("dev-db: {message}");
}

/// The variables `cargo run` sets for this package (`CARGO_MANIFEST_DIR`,
/// `CARGO_PKG_NAME`, ...), kept from the command: a `cargo` it runs would
/// take them as changed and rebuild `ring` and everything above it (its
/// build script tracks `CARGO_MANIFEST_DIR`), and the next `cargo` outside
/// would rebuild them again.
fn package_variables() -> Vec<OsString> {
    std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| {
            name.to_str().is_some_and(|name| {
                name.starts_with("CARGO_PKG_")
                    || name.starts_with("CARGO_MANIFEST_")
                    || matches!(
                        name,
                        "CARGO_CRATE_NAME" | "CARGO_BIN_NAME" | "CARGO_PRIMARY_PACKAGE"
                    )
            })
        })
        .collect()
}
