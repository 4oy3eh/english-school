//! Entry point: sets up logging, then runs a command.
//!
//! - `server`: starts the database and serves the router until Ctrl+C (or,
//!   on Windows, until its console window is closed). The exe (feature
//!   `bundle`) then opens the app in the default browser.
//! - `server create-user <username> <teacher|student>`: creates an account;
//!   the password is read as one line from stdin.
//! - `server import-exam <file.json>`: imports an exam exported by the
//!   previous version as a draft, with the pictures and recordings from the
//!   `assets` folder next to the file.
//! - `server openapi <path>`: writes the OpenAPI document of the API to
//!   `path` (the frontend generates its API client from it).
//! - `server restore <file>`: replaces the database by a dump, with the
//!   server stopped (`backup::restore`).
//! - `server backups`: lists the dumps in the data directory.

use std::{
    io::{BufRead, Write},
    net::SocketAddr,
    path::Path,
    sync::Arc,
    time::Duration,
};

use server::{
    AppState, ai,
    auth::{self, Role},
    backup, db, exams,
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
const USAGE: &str = "usage: server [create-user <username> <teacher|student> | import-exam <file.json> | openapi <path> | restore <file.dump> | backups]";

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
        [command, path] if command == "restore" => restore(Path::new(path)).await,
        [command] if command == "backups" => list_backups(),
        _ => Err(USAGE.into()),
    }
}

/// Starts the database, migrates it and serves the router until Ctrl+C.
async fn serve() -> Result<(), db::Error> {
    let addr: SocketAddr = std::env::var("SERVER_ADDR")
        .unwrap_or_else(|_| DEFAULT_ADDR.to_owned())
        .parse()?;
    let config = Config::from_env()?;
    let data_dir = server::data_dir()?;
    let database = db::Database::from_env(&data_dir).await?;
    let backups = backup::for_server(&database, &data_dir);
    if let Some(backups) = &backups {
        backups.dump_before_migrations(database.pool()).await;
    }
    db::migrate(database.pool()).await?;
    if let Some(backups) = backups {
        tokio::spawn(backup::run_forever(backups, database.pool().clone()));
    }
    server::assignments::give_missing_links(database.pool()).await?;
    tokio::spawn(delete_expired_sessions(PostgresStore::new(
        database.pool().clone(),
    )));
    tokio::spawn(server::results::sweep_forever(database.pool().clone()));
    let ai = Arc::new(ai::Ai {
        providers: ai::api::providers_from_env(),
        worker_token: ai::skill::load_or_create_token(&data_dir)?,
    });
    tokio::spawn(ai::worker::work_forever(
        database.pool().clone(),
        ai.clone(),
    ));

    let listener = tokio::net::TcpListener::bind(addr).await?;
    let addr = listener.local_addr()?;
    tracing::info!(%addr, "server listening; press Ctrl+C or close this window to stop");
    #[cfg(feature = "bundle")]
    open_browser(addr);
    let mut state = AppState::new(
        database.pool().clone(),
        config,
        data_dir.join(exams::ASSETS_DIR),
    )?;
    state.ai = ai;
    state.network.set_local(addr);
    let network = state.network.clone();
    let app = server::router(state).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    network.close();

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

    let database = db::Database::from_env(&server::data_dir()?).await?;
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
    let data_dir = server::data_dir()?;
    let database = db::Database::from_env(&data_dir).await?;
    db::migrate(database.pool()).await?;
    let assets_dir = data_dir.join(exams::ASSETS_DIR);
    let imported = exams::import_exam(database.pool(), file, &assets_dir).await;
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

/// Replaces the database by the dump `file`; like `create-user`, run it
/// while the server is stopped.
async fn restore(file: &Path) -> Result<(), db::Error> {
    let data_dir = server::data_dir()?;
    let database = db::Database::from_env(&data_dir).await?;
    let restored = backup::restore(&database, &data_dir, file).await;
    database.stop().await?;
    let restored = restored?;
    tracing::info!(
        replaced = restored.replaced,
        migration = restored.migration,
        tables = restored.tables,
        rows = restored.rows,
        counts_checked = restored.counts_checked,
        asset_sequence = restored.asset_sequence,
        "database restored; the replaced one is kept under its new name. Start the app: it applies newer migrations"
    );
    Ok(())
}

/// Lists the dumps in the data directory, oldest first: name, size, and
/// whether its info file is there; needs no database.
fn list_backups() -> Result<(), db::Error> {
    let dir = server::data_dir()?.join(backup::DIR);
    if !dir.exists() {
        tracing::info!(dir = %dir.display(), "no backups yet");
        return Ok(());
    }
    let mut out = std::io::stdout().lock();
    for dump in backup::list(&dir)? {
        let bytes = std::fs::metadata(&dump.path)?.len();
        let state = if dump.info.is_some() {
            "good"
        } else {
            "no info file"
        };
        writeln!(out, "{}  {bytes} bytes  {state}", dump.path.display())?;
    }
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

/// Opens the app in the default browser; a failure (no browser, a server
/// without a desktop) is logged and the server keeps running.
#[cfg(feature = "bundle")]
fn open_browser(addr: SocketAddr) {
    let url = format!("http://{addr}/");
    match webbrowser::open(&url) {
        Ok(()) => tracing::info!(%url, "opened in the browser"),
        Err(error) => {
            tracing::warn!(%error, %url, "cannot open the browser; open the address by hand");
        }
    }
}

/// Resolves when the process receives Ctrl+C or, on Windows, when its
/// console window is closed, so the embedded database stops cleanly either
/// way. Windows gives a closing console a few seconds; Tokio keeps the
/// process alive for them, which is enough for Postgres's fast shutdown.
async fn shutdown_signal() {
    tokio::select! {
        result = tokio::signal::ctrl_c() => {
            if let Err(error) = result {
                tracing::error!(%error, "cannot listen for Ctrl+C; stopping now");
            }
        }
        () = console_closed() => tracing::info!("console window closed; stopping"),
    }
}

/// Resolves when the console window of the process is closed.
#[cfg(windows)]
async fn console_closed() {
    match tokio::signal::windows::ctrl_close() {
        Ok(mut closed) => {
            closed.recv().await;
        }
        Err(error) => {
            tracing::error!(%error, "cannot listen for the console window closing");
            std::future::pending::<()>().await;
        }
    }
}

/// Never resolves: only Windows has a console window to close.
#[cfg(not(windows))]
async fn console_closed() {
    std::future::pending::<()>().await;
}
