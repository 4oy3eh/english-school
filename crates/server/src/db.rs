//! Database: connects to `PostgreSQL`, starting an embedded server when no
//! external one is configured, and applies the migrations.
//!
//! `DATABASE_URL` set: any external Postgres (Docker, a server). Not set: an
//! embedded Postgres from [`postgresql_embedded`], downloaded on first use and
//! kept in [`EMBEDDED_DATA_DIR`] between runs.

use std::{path::Path, time::Duration};

use postgresql_embedded::{PostgreSQL, Settings, SettingsBuilder, V18};
use sqlx::PgPool;
use tower_sessions_sqlx_store::PostgresStore;

/// Error type of the database setup: every failure is reported, not handled.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// Name of the application database inside the embedded server.
pub const DATABASE_NAME: &str = "english_school";

/// Directory of the embedded server's data and password, relative to the
/// working directory.
pub const EMBEDDED_DATA_DIR: &str = ".data";

/// Limit for one `initdb`/`pg_ctl` call of the embedded server; the crate's
/// 5 s default is too short for `initdb` on Windows.
const COMMAND_TIMEOUT: Duration = Duration::from_mins(1);

/// A connection pool and, for an embedded server, the server it talks to.
///
/// Dropping it stops an embedded server; call [`Database::stop`] to stop it
/// cleanly and see errors.
pub struct Database {
    pool: PgPool,
    embedded: Option<PostgreSQL>,
}

impl Database {
    /// Connects as configured: `DATABASE_URL` if set, otherwise the embedded
    /// server with persistent data in [`EMBEDDED_DATA_DIR`].
    ///
    /// # Errors
    ///
    /// Fails when the server cannot be installed or started, or the
    /// connection fails.
    pub async fn from_env() -> Result<Self, Error> {
        match std::env::var("DATABASE_URL") {
            Ok(url) => {
                tracing::info!("connecting to the database from DATABASE_URL");
                Ok(Self {
                    pool: PgPool::connect(&url).await?,
                    embedded: None,
                })
            }
            Err(_) => Self::embedded(persistent_settings(Path::new(EMBEDDED_DATA_DIR))?).await,
        }
    }

    /// Starts a throwaway embedded server whose data is deleted when it
    /// stops: for tests and tools.
    ///
    /// # Errors
    ///
    /// Fails when the server cannot be installed or started, or the
    /// connection fails.
    pub async fn temporary() -> Result<Self, Error> {
        let settings = SettingsBuilder::new()
            .version(V18.clone())
            .timeout(Some(COMMAND_TIMEOUT))
            .build();
        Self::embedded(settings).await
    }

    /// Installs (on first use), starts and connects to an embedded server,
    /// creating [`DATABASE_NAME`] if it does not exist yet. The server
    /// listens on localhost only.
    async fn embedded(mut settings: Settings) -> Result<Self, Error> {
        if settings.port == 0 {
            settings.port = free_local_port()?;
        }
        settings
            .configuration
            .insert("listen_addresses".to_owned(), "localhost".to_owned());
        let mut server = PostgreSQL::new(settings);
        server.setup().await?;
        stop_leftover(&server).await;
        server.start().await?;
        if !server.database_exists(DATABASE_NAME).await? {
            server.create_database(DATABASE_NAME).await?;
        }
        let pool = PgPool::connect(&server.settings().url(DATABASE_NAME)).await?;
        tracing::info!(port = server.settings().port, "embedded database started");
        Ok(Self {
            pool,
            embedded: Some(server),
        })
    }

    /// The connection pool.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Closes the pool and stops an embedded server.
    ///
    /// # Errors
    ///
    /// Fails when the embedded server does not stop.
    pub async fn stop(self) -> Result<(), Error> {
        self.pool.close().await;
        if let Some(server) = &self.embedded {
            server.stop().await?;
        }
        Ok(())
    }
}

/// Applies the migrations in `migrations/` that the database has not seen,
/// then creates the session table of `tower-sessions-sqlx-store` if missing
/// (schema `tower_sessions`, owned by that crate).
///
/// # Errors
///
/// Fails when a migration fails or an applied one was changed.
pub async fn migrate(pool: &PgPool) -> Result<(), Error> {
    sqlx::migrate!().run(pool).await?;
    PostgresStore::new(pool.clone()).migrate().await?;
    Ok(())
}

/// A free TCP port on the loopback interface.
///
/// `postgresql_embedded` finds one by binding `0.0.0.0`, which makes Windows
/// Firewall ask whether every new test binary may accept network
/// connections; binding `127.0.0.1` does not.
fn free_local_port() -> Result<u16, Error> {
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}

/// Stops a server left running on the same data directory by a process that
/// was killed (an IDE stop button, a closed terminal): it holds the data
/// directory, so a new start would fail.
///
/// A failure is logged, not returned: with a stale `postmaster.pid` and no
/// process `pg_ctl stop` fails, while Postgres itself handles that file on
/// start.
async fn stop_leftover(server: &PostgreSQL) {
    if !server.settings().data_dir.join("postmaster.pid").exists() {
        return;
    }
    tracing::warn!("embedded database was left running; stopping it");
    if let Err(error) = server.stop().await {
        tracing::warn!(%error, "no leftover embedded database stopped");
    }
}

/// Settings of an embedded server that keeps its data in `dir`.
///
/// The password is generated on the first run and written to `dir`; later
/// runs read it back, because the data directory only accepts that password.
fn persistent_settings(dir: &Path) -> Result<Settings, Error> {
    std::fs::create_dir_all(dir)?;
    let password_file = dir.join("pgpass");
    let mut builder = SettingsBuilder::new()
        .version(V18.clone())
        .timeout(Some(COMMAND_TIMEOUT))
        .data_dir(dir.join("postgres"))
        .password_file(&password_file)
        .temporary(false);
    if password_file.exists() {
        builder = builder.password(std::fs::read_to_string(&password_file)?);
    }
    Ok(builder.build())
}
