//! Database: connects to `PostgreSQL`, starting an embedded server when no
//! external one is configured, and applies the migrations.
//!
//! `DATABASE_URL` set: any external Postgres (Docker, a server). Not set: an
//! embedded Postgres from [`postgresql_embedded`] with its data kept between
//! runs in the server's data directory ([`crate::data_dir`]).
//!
//! The release is [`POSTGRES_VERSION`] everywhere. A development build
//! downloads it on first use to `~/.theseus/postgresql/`; the exe (feature
//! `bundle`) carries the archive and unpacks it next to its data.

use std::{path::Path, time::Duration};

use postgresql_embedded::{PostgreSQL, Settings, VersionReq};
use sqlx::{PgPool, migrate::Migrator};
use tower_sessions_sqlx_store::PostgresStore;

/// Error type of the database setup: every failure is reported, not handled.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// Name of the application database inside the embedded server.
pub const DATABASE_NAME: &str = "english_school";

/// The Postgres release of every embedded server, as a version requirement
/// (`=18.7.0`): `POSTGRESQL_VERSION` in `.cargo/config.toml`, which the
/// `bundled` build of `postgresql_embedded` reads too.
pub const POSTGRES_VERSION: &str = env!("POSTGRESQL_VERSION");

/// Limit for one `initdb`/`pg_ctl` call of the embedded server; the crate's
/// 5 s default is too short for `initdb` on Windows, and 1 minute was too
/// short while the gate's tests, e2e and builds ran next to the backup
/// test's two fresh servers (`tests/backup.rs`). It only bounds a hang.
const COMMAND_TIMEOUT: Duration = Duration::from_mins(3);

/// The migrations in `migrations/`, embedded in the binary.
pub static MIGRATOR: Migrator = sqlx::migrate!();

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
    /// server with persistent data in `data_dir`.
    ///
    /// # Errors
    ///
    /// Fails when the server cannot be installed or started, or the
    /// connection fails.
    pub async fn from_env(data_dir: &Path) -> Result<Self, Error> {
        match std::env::var("DATABASE_URL") {
            Ok(url) => {
                tracing::info!("connecting to the database from DATABASE_URL");
                Ok(Self {
                    pool: PgPool::connect(&url).await?,
                    embedded: None,
                })
            }
            Err(_) => Self::persistent(data_dir).await,
        }
    }

    /// Starts the embedded server with persistent data in `data_dir`,
    /// whatever `DATABASE_URL` says: the server's own data, and the tests
    /// of backups, which need a data folder of their own.
    ///
    /// # Errors
    ///
    /// Fails when the server cannot be installed or started, or the
    /// connection fails.
    pub async fn persistent(data_dir: &Path) -> Result<Self, Error> {
        Self::embedded(persistent_settings(data_dir)?).await
    }

    /// Starts a throwaway embedded server whose data is deleted when it
    /// stops: for tests and tools.
    ///
    /// # Errors
    ///
    /// Fails when the server cannot be installed or started, or the
    /// connection fails.
    pub async fn temporary() -> Result<Self, Error> {
        Self::embedded(base_settings(None)?).await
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

    /// The settings of the embedded server (its binaries, port, user and
    /// password); `None` with `DATABASE_URL`.
    #[must_use]
    pub fn embedded_settings(&self) -> Option<&Settings> {
        self.embedded.as_ref().map(PostgreSQL::settings)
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
    MIGRATOR.run(pool).await?;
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

/// Settings shared by every embedded server: [`POSTGRES_VERSION`], installed
/// in its own folder under `installations` (the crate's download folder when
/// `None`), and [`COMMAND_TIMEOUT`]. The data are in a new folder in the temp
/// folder, deleted when the server stops, unless the caller sets its own.
///
/// The folder is set here, not left to the crate: with an exact version, and
/// always with the `bundled` feature, the crate installs into the folder it
/// is given without a version subfolder, and skips the install when that
/// folder exists already (as `~/.theseus/postgresql/` does).
fn base_settings(installations: Option<&Path>) -> Result<Settings, Error> {
    let mut settings = crate_defaults()?;
    let release = POSTGRES_VERSION.trim_start_matches('=');
    settings.installation_dir = installations
        .unwrap_or(&settings.installation_dir)
        .join(release);
    settings.version = VersionReq::parse(POSTGRES_VERSION)?;
    settings.timeout = Some(COMMAND_TIMEOUT);
    Ok(settings)
}

/// The crate's default settings without the folders they leave behind.
///
/// `Settings::new` creates two folders in the temp folder and keeps them: a
/// data folder and a folder for the password file. The crate deletes the
/// data folder and the password file when a temporary server stops, never
/// the password file's folder, and neither when the caller sets its own
/// paths: test runs left thousands of empty `.tmp*` folders. So both are
/// deleted here (`initdb` creates the data folder again), and the password
/// file goes next to the data folder.
fn crate_defaults() -> Result<Settings, Error> {
    let mut settings = Settings::default();
    let temp = std::env::temp_dir();
    let kept = [settings.password_file.parent(), Some(&settings.data_dir)];
    for folder in kept.into_iter().flatten() {
        if folder.starts_with(&temp) && folder.exists() {
            std::fs::remove_dir(folder)?;
        }
    }
    settings.password_file = settings.data_dir.with_extension("pgpass");
    Ok(settings)
}

/// Settings of an embedded server that keeps its data in `dir`, with the
/// Postgres releases next to the data for the exe, which carries the
/// archive, and in the crate's download folder, shared with the tests, for a
/// development build.
///
/// The password is generated on the first run and written to `dir`; later
/// runs read it back, because the data directory only accepts that password.
fn persistent_settings(dir: &Path) -> Result<Settings, Error> {
    std::fs::create_dir_all(dir)?;
    let installations = cfg!(feature = "bundle").then(|| dir.join("postgresql"));
    let mut settings = base_settings(installations.as_deref())?;
    settings.data_dir = dir.join("postgres");
    settings.password_file = dir.join("pgpass");
    settings.temporary = false;
    if settings.password_file.exists() {
        settings.password = std::fs::read_to_string(&settings.password_file)?;
    }
    Ok(settings)
}
