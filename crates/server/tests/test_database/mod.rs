//! A database of its own for every integration test.
//!
//! With `DATABASE_URL` set (`mise run rust-test` runs the tests under
//! `dev-db`, which starts one throwaway Postgres for the whole run), each
//! test gets a new database on that server: a copy of a template migrated
//! once per test binary, which takes milliseconds. Without it (one test run
//! from an IDE) each test starts an embedded Postgres of its own and
//! migrates it, which takes seconds.
//!
//! A test that fails before [`TestDatabase::stop`] leaves its database
//! behind; `dev-db` deletes the whole server when the run ends.

use std::{
    str::FromStr,
    sync::atomic::{AtomicUsize, Ordering},
};

use server::db;
use sqlx::{
    AssertSqlSafe, Connection, PgConnection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use tokio::sync::OnceCell;

/// Connections of one test's pool: the server is shared by every test that
/// runs at the same time, and its limit is 100.
const MAX_CONNECTIONS: u32 = 4;

/// The template of this test binary, migrated by its first test.
static TEMPLATE: OnceCell<String> = OnceCell::const_new();

/// Numbers the databases of this test binary.
static NEXT_DATABASE: AtomicUsize = AtomicUsize::new(0);

/// A test's database and the server it lives on.
pub struct TestDatabase {
    pool: PgPool,
    server: Server,
}

/// Where a [`TestDatabase`] lives.
enum Server {
    /// A database `name` on the server of `DATABASE_URL`.
    Shared {
        admin: PgConnectOptions,
        name: String,
    },
    /// An embedded server of its own.
    Own(db::Database),
}

impl TestDatabase {
    /// A database with every migration applied.
    pub async fn migrated() -> Result<Self, db::Error> {
        let Some(admin) = admin_options()? else {
            let database = db::Database::temporary().await?;
            db::migrate(database.pool()).await?;
            return Ok(Self::own(database));
        };
        let template = TEMPLATE.get_or_try_init(|| create_template(&admin)).await?;
        Self::shared(admin, &format!("TEMPLATE {template}")).await
    }

    /// A database without the migrations, for the test that applies them.
    #[allow(
        dead_code,
        reason = "only the migrations test starts from an empty database"
    )]
    pub async fn empty() -> Result<Self, db::Error> {
        match admin_options()? {
            Some(admin) => Self::shared(admin, "").await,
            None => Ok(Self::own(db::Database::temporary().await?)),
        }
    }

    /// A migrated database on an embedded server with its data in `dir`,
    /// whatever `DATABASE_URL` says: for the backup tests, which dump and
    /// restore a data folder.
    #[allow(dead_code, reason = "only the backup tests keep a data folder")]
    pub async fn persistent(dir: &std::path::Path) -> Result<Self, db::Error> {
        let database = db::Database::persistent(dir).await?;
        db::migrate(database.pool()).await?;
        Ok(Self::own(database))
    }

    /// The embedded server of a database that has one of its own.
    #[allow(dead_code, reason = "only the backup tests dump a database")]
    pub fn database(&self) -> Option<&db::Database> {
        match &self.server {
            Server::Own(database) => Some(database),
            Server::Shared { .. } => None,
        }
    }

    /// The connection pool of this database.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Closes the pool and removes the database, or stops its own server.
    pub async fn stop(self) -> Result<(), db::Error> {
        self.pool.close().await;
        match self.server {
            Server::Shared { admin, name } => drop_database(&admin, &name).await,
            Server::Own(database) => database.stop().await,
        }
    }

    /// Wraps a database on an embedded server of its own.
    fn own(database: db::Database) -> Self {
        Self {
            pool: database.pool().clone(),
            server: Server::Own(database),
        }
    }

    /// Creates a new database on the shared server with the `CREATE DATABASE`
    /// options `options` and connects to it.
    async fn shared(admin: PgConnectOptions, options: &str) -> Result<Self, db::Error> {
        let name = format!(
            "test_{}_{}",
            std::process::id(),
            NEXT_DATABASE.fetch_add(1, Ordering::Relaxed)
        );
        execute(&admin, &format!("CREATE DATABASE {name} {options}")).await?;
        let pool = PgPoolOptions::new()
            .max_connections(MAX_CONNECTIONS)
            .connect_with(admin.clone().database(&name))
            .await?;
        Ok(Self {
            pool,
            server: Server::Shared { admin, name },
        })
    }
}

/// The connection options of `DATABASE_URL`, if it is set.
fn admin_options() -> Result<Option<PgConnectOptions>, db::Error> {
    match std::env::var("DATABASE_URL") {
        Ok(url) => Ok(Some(PgConnectOptions::from_str(&url)?)),
        Err(_) => Ok(None),
    }
}

/// Creates and migrates the template of this test binary; returns its name.
///
/// Its connections are closed before it returns: Postgres copies a database
/// only while nobody is connected to it.
async fn create_template(admin: &PgConnectOptions) -> Result<String, db::Error> {
    let name = format!("template_{}", std::process::id());
    // A first test that failed half-way may have left it behind.
    drop_database(admin, &name).await?;
    execute(admin, &format!("CREATE DATABASE {name}")).await?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(admin.clone().database(&name))
        .await?;
    db::migrate(&pool).await?;
    pool.close().await;
    Ok(name)
}

/// Removes the database `name` if it exists, closing its connections.
async fn drop_database(admin: &PgConnectOptions, name: &str) -> Result<(), db::Error> {
    execute(
        admin,
        &format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"),
    )
    .await
}

/// Runs one statement on a connection of its own to the `DATABASE_URL`
/// database. `CREATE DATABASE` and `DROP DATABASE` cannot run in a
/// transaction, and a test's runtime ends with the test, so nothing is kept.
async fn execute(admin: &PgConnectOptions, statement: &str) -> Result<(), db::Error> {
    let mut connection = PgConnection::connect_with(admin).await?;
    // Names are made here from numbers, never from input.
    sqlx::raw_sql(AssertSqlSafe(statement))
        .execute(&mut connection)
        .await?;
    connection.close().await?;
    Ok(())
}
