//! Entry point: sets up logging, then runs a command.
//!
//! - `server`: starts the database and serves the router until Ctrl+C.
//! - `server create-user <username> <teacher|student>`: creates an account;
//!   the password is read as one line from stdin.
//! - `server import-exam <file.json>`: imports an exam exported by the
//!   previous version as a draft, with the pictures and recordings from the
//!   `assets` folder next to the file.
//! - `server openapi <path>`: writes the OpenAPI document of the API to
//!   `path` (the frontend generates its API client from it).

use std::{
    io::BufRead,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use server::{
    AppState,
    auth::{self, Role},
    db, exams,
    flashcards::Config,
};
use tower_sessions::session_store::ExpiredDeletion;
use tower_sessions_sqlx_store::PostgresStore;
use tracing_subscriber::EnvFilter;

/// Address the server listens on when `SERVER_ADDR` is not set.
const DEFAULT_ADDR: &str = "127.0.0.1:8080";

/// How often expired sessions are deleted from the database.
const EXPIRED_SESSIONS_PERIOD: Duration = Duration::from_hours(1);

/// Command-line usage, returned as the error for unknown arguments.
const USAGE: &str = "usage: server [create-user <username> <teacher|student> | import-exam <file.json> | openapi <path>]";

#[tokio::main]
async fn main() -> Result<(), db::Error> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => serve().await,
        [command, username, role] if command == "create-user" => create_user(username, role).await,
        [command, path] if command == "import-exam" => import_exam(Path::new(path)).await,
        [command, path] if command == "openapi" => write_openapi(path),
        _ => Err(USAGE.into()),
    }
}

/// Starts the database, migrates it and serves the router until Ctrl+C.
async fn serve() -> Result<(), db::Error> {
    let addr: SocketAddr = std::env::var("SERVER_ADDR")
        .unwrap_or_else(|_| DEFAULT_ADDR.to_owned())
        .parse()?;
    let config = Config::from_env()?;
    let database = db::Database::from_env().await?;
    db::migrate(database.pool()).await?;
    tokio::spawn(delete_expired_sessions(PostgresStore::new(
        database.pool().clone(),
    )));

    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "server listening");
    let state = AppState::new(
        database.pool().clone(),
        config,
        PathBuf::from(exams::ASSETS_DIR),
    )?;
    axum::serve(listener, server::router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    database.stop().await?;
    tracing::info!("server stopped");
    Ok(())
}

/// Creates an account; the password comes as one line from stdin.
///
/// With the embedded database, run it while the server is stopped: both
/// would use the same data directory.
async fn create_user(username: &str, role: &str) -> Result<(), db::Error> {
    let role = Role::parse(role).ok_or(USAGE)?;
    tracing::info!("type the password and press Enter");
    let mut password = String::new();
    std::io::stdin().lock().read_line(&mut password)?;
    let password = password.trim_end_matches(['\r', '\n']).to_owned();

    let database = db::Database::from_env().await?;
    db::migrate(database.pool()).await?;
    let created = auth::create_user(database.pool(), username, password, role).await;
    database.stop().await?;
    let id = created?;
    tracing::info!(id, username, role = role.as_str(), "user created");
    Ok(())
}

/// Imports an exam file as a draft; like `create-user`, run it while the
/// server is stopped when the database is embedded.
async fn import_exam(file: &Path) -> Result<(), db::Error> {
    let database = db::Database::from_env().await?;
    db::migrate(database.pool()).await?;
    let imported = exams::import_exam(database.pool(), file, Path::new(exams::ASSETS_DIR)).await;
    database.stop().await?;
    let imported = imported?;
    tracing::info!(
        id = imported.id,
        sections = imported.sections,
        items = imported.items,
        assets = imported.assets,
        "exam imported as a draft; preview and publish it on the Exams page"
    );
    Ok(())
}

/// Writes the OpenAPI document as pretty JSON with a final newline; needs
/// no database.
fn write_openapi(path: &str) -> Result<(), db::Error> {
    let mut json = server::openapi().to_pretty_json()?;
    json.push('\n');
    std::fs::write(path, json)?;
    tracing::info!(path, "OpenAPI document written");
    Ok(())
}

/// Deletes expired sessions every [`EXPIRED_SESSIONS_PERIOD`]; logs the
/// error if the loop stops.
async fn delete_expired_sessions(store: PostgresStore) {
    if let Err(error) = store
        .continuously_delete_expired(EXPIRED_SESSIONS_PERIOD)
        .await
    {
        tracing::error!(%error, "expired sessions are no longer deleted");
    }
}

/// Resolves when the process receives Ctrl+C.
async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "cannot listen for Ctrl+C; stopping now");
    }
}
