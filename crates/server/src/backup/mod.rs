//! Backups of the database (step 6.1a): `pg_dump` files in the data
//! directory, made every hour while the data changes and before every
//! migration, pruned by [`retention`], and the `restore` command.
//!
//! A dump is `<data_dir>/backups/english_school-<UTC time>-<kind>.dump`
//! (`pg_dump -Fc`) with an info file of the same name ending `.json`
//! ([`Info`]). A dump counts as good once both exist: the info file is
//! written before the dump gets its name.

mod dump;
mod restore;
pub mod retention;
#[cfg(test)]
mod retention_tests;
mod schedule;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
    time::Instant,
};

use serde::{Deserialize, Serialize};
use sqlx::{PgPool, postgres::PgConnectOptions};
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time};

use crate::db::{Database, Error};

pub use dump::row_counts;
pub use restore::{Restored, restore};
pub use schedule::run_forever;

/// Folder of the dumps in the data directory.
pub const DIR: &str = "backups";

/// Start of the name of every dump this app writes; retention deletes no
/// file without it.
const PREFIX: &str = "english_school-";

/// Ending of a dump.
const DUMP: &str = ".dump";

/// Ending of a dump's info file.
const INFO: &str = ".json";

/// Ending of a file still being written.
const PARTIAL: &str = ".partial";

/// File of the last failed backup, in [`DIR`].
const LAST_FAILURE: &str = "last-failure.json";

/// Why a dump was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// By the hourly schedule.
    Hourly,
    /// Asked for by the teacher.
    Manual,
    /// Before the migration with this version ran.
    BeforeMigration(i64),
    /// Of the database a restore replaced.
    BeforeRestore,
}

impl Kind {
    /// The kind as it appears in a file name: `hourly`, `manual`,
    /// `before-migration-0029`, `before-restore`.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Hourly => "hourly".to_owned(),
            Self::Manual => "manual".to_owned(),
            Self::BeforeMigration(version) => format!("before-migration-{version:04}"),
            Self::BeforeRestore => "before-restore".to_owned(),
        }
    }

    /// The kind of a [`Kind::label`]; `None` for anything else.
    #[must_use]
    pub fn parse(label: &str) -> Option<Self> {
        match label {
            "hourly" => Some(Self::Hourly),
            "manual" => Some(Self::Manual),
            "before-restore" => Some(Self::BeforeRestore),
            _ => label
                .strip_prefix("before-migration-")
                .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|digits| digits.parse().ok())
                .map(Self::BeforeMigration),
        }
    }
}

/// The info file of a dump: what the dump holds, taken in the snapshot the
/// dump was made from, and the checksum of the dump file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Info {
    /// [`Kind::label`] of the dump.
    pub kind: String,
    /// When the dump started, UTC (`2026-12-26T10:15:03Z`).
    pub created_at: String,
    /// Size of the dump file.
    pub bytes: u64,
    /// SHA-256 of the dump file, lowercase hex.
    pub sha256: String,
    /// The last migration applied to the database; `None` before the first.
    pub migration: Option<i64>,
    /// `server_version` of the Postgres that was dumped.
    pub postgres: String,
    /// `pg_current_wal_lsn()` in the snapshot: a later dump is needed only
    /// once it moved.
    pub wal_lsn: String,
    /// Rows of every table (`schema.table`), the sessions table aside.
    pub row_counts: BTreeMap<String, i64>,
}

/// A dump in the backups folder, named by this app.
#[derive(Debug, Clone)]
pub struct Listed {
    /// The dump file.
    pub path: PathBuf,
    /// Its name without the ending, shared with its info file.
    pub stem: String,
    /// Why it was made.
    pub kind: Kind,
    /// When it started, UTC.
    pub created: OffsetDateTime,
    /// Its info file; `None` when missing or unreadable (not a good dump).
    pub info: Option<Info>,
}

/// A failed backup, kept in memory and in [`LAST_FAILURE`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    /// When it failed, UTC.
    pub at: String,
    /// [`Kind::label`] of the dump that failed.
    pub kind: String,
    /// The error.
    pub error: String,
}

/// What `pg_dump` and `pg_restore` connect to and where they are.
#[derive(Debug, Clone)]
pub struct Target {
    /// Folder of `pg_dump`, `pg_restore`.
    pub bin_dir: PathBuf,
    /// The application database (sqlx connects with these).
    pub options: PgConnectOptions,
    /// Password the tools get in `PGPASSWORD`; `None` leaves it to libpq
    /// (`PGPASSWORD` or the pgpass file of the developer).
    pub password: Option<String>,
}

impl Target {
    /// The target of `database`: the embedded server's own binaries, or with
    /// `DATABASE_URL` the binaries in `PG_BIN_DIR`; `None` (backups off)
    /// with `DATABASE_URL` and no `PG_BIN_DIR`.
    #[must_use]
    pub fn of(database: &Database) -> Option<Self> {
        let options = (*database.pool().connect_options()).clone();
        if let Some(settings) = database.embedded_settings() {
            return Some(Self {
                bin_dir: settings.binary_dir(),
                options,
                password: Some(settings.password.clone()),
            });
        }
        let bin_dir = std::env::var_os("PG_BIN_DIR")?;
        Some(Self {
            bin_dir: PathBuf::from(bin_dir),
            options,
            password: None,
        })
    }

    /// Name of the application database.
    #[must_use]
    pub fn database(&self) -> &str {
        self.options
            .get_database()
            .unwrap_or(crate::db::DATABASE_NAME)
    }

    /// A command running the Postgres tool `program` against `database`:
    /// connection and password in the environment (never in the arguments),
    /// no stdin, stderr captured, killed when dropped, no console window.
    fn command(&self, program: &str, database: &str) -> tokio::process::Command {
        let path = self
            .bin_dir
            .join(format!("{program}{}", std::env::consts::EXE_SUFFIX));
        let mut command = tokio::process::Command::new(path);
        command
            .env("PGHOST", self.options.get_host())
            .env("PGPORT", self.options.get_port().to_string())
            .env("PGUSER", self.options.get_username())
            .env("PGDATABASE", database)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(password) = &self.password {
            command.env("PGPASSWORD", password);
        }
        #[cfg(windows)]
        {
            /// `CREATE_NO_WINDOW`: no console flashes up for the tool.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command
    }
}

/// The backups of one database: the folder, the tools, a lock so two dumps
/// never run at once, and the last failure.
#[derive(Debug)]
pub struct Backups {
    dir: PathBuf,
    target: Target,
    lock: tokio::sync::Mutex<()>,
    last_failure: Mutex<Option<Failure>>,
}

impl Backups {
    /// The backups in `<data_dir>/backups` of `target`: creates the folder
    /// and deletes what an interrupted run left (`*.partial`, an info file
    /// without its dump).
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be created or read.
    pub fn open(data_dir: &Path, target: Target) -> Result<Self, Error> {
        let dir = data_dir.join(DIR);
        std::fs::create_dir_all(&dir)?;
        remove_leftovers(&dir)?;
        Ok(Self {
            dir,
            target,
            lock: tokio::sync::Mutex::new(()),
            last_failure: Mutex::new(None),
        })
    }

    /// The folder of the dumps.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The last failed backup since the start, if any.
    #[must_use]
    pub fn last_failure(&self) -> Option<Failure> {
        self.last_failure
            .lock()
            .ok()
            .and_then(|failure| failure.clone())
    }

    /// Dumps the database through `pool`, then prunes old dumps; one log
    /// line either way. A failure is recorded ([`Backups::last_failure`],
    /// [`LAST_FAILURE`]), its partial files deleted, and nothing pruned.
    ///
    /// # Errors
    ///
    /// Fails when the dump fails; the error is logged already.
    pub async fn dump(&self, pool: &PgPool, kind: Kind) -> Result<Listed, Error> {
        let _running = self.lock.lock().await;
        let started = Instant::now();
        match dump::write(&self.dir, &self.target, pool, kind).await {
            Ok(dump) => {
                let pruned = self.prune();
                tracing::info!(
                    file = %dump.path.display(),
                    bytes = dump.info.as_ref().map_or(0, |info| info.bytes),
                    seconds = started.elapsed().as_secs_f32(),
                    pruned,
                    "backup done"
                );
                Ok(dump)
            }
            Err(error) => {
                if let Err(removed) = remove_leftovers(&self.dir) {
                    tracing::warn!(error = %removed, "backup: partial files not removed");
                }
                self.record_failure(kind, &error);
                tracing::error!(kind = kind.label(), %error, "backup failed");
                Err(error)
            }
        }
    }

    /// Dumps the database before the migrations this app would apply to
    /// it, when it has any applied already and some are new. A failure is
    /// logged and the start goes on: the hourly dumps are there too.
    pub async fn dump_before_migrations(&self, pool: &PgPool) {
        match dump::first_pending_migration(pool).await {
            Ok(Some(version)) => {
                // Logged and recorded by `dump`.
                drop(self.dump(pool, Kind::BeforeMigration(version)).await);
            }
            Ok(None) => {}
            Err(error) => {
                self.record_failure(Kind::BeforeMigration(0), &error);
                tracing::error!(%error, "backup before the migrations: cannot read them");
            }
        }
    }

    /// Keeps `error` as the last failure, in memory and in its file.
    fn record_failure(&self, kind: Kind, error: &Error) {
        let failure = Failure {
            at: iso(OffsetDateTime::now_utc()),
            kind: kind.label(),
            error: error.to_string(),
        };
        let written = serde_json::to_vec_pretty(&failure)
            .map_err(Error::from)
            .and_then(|json| Ok(std::fs::write(self.dir.join(LAST_FAILURE), json)?));
        if let Err(error) = written {
            tracing::warn!(%error, "backup: the failure was not written to its file");
        }
        if let Ok(mut last) = self.last_failure.lock() {
            *last = Some(failure);
        }
    }

    /// Deletes the dumps [`retention::expired`] gives up; the number
    /// deleted. Errors are logged.
    fn prune(&self) -> usize {
        let listed = match list(&self.dir) {
            Ok(listed) => listed,
            Err(error) => {
                tracing::warn!(%error, "backup: old dumps not pruned");
                return 0;
            }
        };
        let candidates: Vec<retention::Candidate> = listed
            .iter()
            .filter(|dump| dump.info.is_some())
            .map(|dump| retention::Candidate {
                stem: dump.stem.clone(),
                kind: dump.kind,
                local: local(dump.created),
            })
            .collect();
        let mut pruned = 0;
        for stem in retention::expired(&candidates) {
            for ending in [DUMP, INFO] {
                let path = self.dir.join(format!("{stem}{ending}"));
                match std::fs::remove_file(&path) {
                    Ok(()) => pruned += usize::from(ending == DUMP),
                    Err(error) => {
                        tracing::warn!(%error, path = %path.display(), "backup: not pruned");
                    }
                }
            }
        }
        pruned
    }
}

/// The backups of the running server, or `None` (logged) when they are
/// off: `DATABASE_URL` without `PG_BIN_DIR`, or a folder that cannot be
/// made. Never fails the start.
#[must_use]
pub fn for_server(database: &Database, data_dir: &Path) -> Option<Arc<Backups>> {
    let Some(target) = Target::of(database) else {
        tracing::info!("backups are off: DATABASE_URL is set and PG_BIN_DIR is not");
        return None;
    };
    match Backups::open(data_dir, target) {
        Ok(backups) => Some(Arc::new(backups)),
        Err(error) => {
            tracing::error!(%error, "backups are off: their folder cannot be used");
            None
        }
    }
}

/// The dumps in `dir` named by this app, oldest first. Other files are
/// left out.
///
/// # Errors
///
/// Fails when the folder cannot be read.
pub fn list(dir: &Path) -> Result<Vec<Listed>, Error> {
    let mut listed = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(stem) = name.strip_suffix(DUMP) else {
            continue;
        };
        let Some((created, kind)) = parse_stem(stem) else {
            continue;
        };
        let info = std::fs::read(dir.join(format!("{stem}{INFO}")))
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok());
        listed.push(Listed {
            stem: stem.to_owned(),
            path,
            kind,
            created,
            info,
        });
    }
    listed.sort_by_key(|dump| dump.created);
    Ok(listed)
}

/// The name without ending of a dump started at `created` (UTC) for `kind`:
/// `english_school-20261226T101503Z-hourly`.
fn stem_of(created: OffsetDateTime, kind: Kind) -> String {
    format!("{PREFIX}{}-{}", stamp(created), kind.label())
}

/// The start and kind of a dump named by [`stem_of`]; `None` for any other
/// name.
fn parse_stem(stem: &str) -> Option<(OffsetDateTime, Kind)> {
    let rest = stem.strip_prefix(PREFIX)?;
    let (stamp, kind) = rest.split_once('-')?;
    Some((parse_stamp(stamp)?, Kind::parse(kind)?))
}

/// `20261226T101503Z` for a UTC time.
fn stamp(at: OffsetDateTime) -> String {
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}

/// The UTC time of a [`stamp`].
fn parse_stamp(stamp: &str) -> Option<OffsetDateTime> {
    let digits = stamp.strip_suffix('Z')?;
    let (day, time) = digits.split_once('T')?;
    if day.len() != 8
        || time.len() != 6
        || !(day.bytes().chain(time.bytes())).all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let number = |text: &str, from: usize, to: usize| text.get(from..to)?.parse::<u8>().ok();
    let year = day.get(0..4)?.parse().ok()?;
    let month = Month::try_from(number(day, 4, 6)?).ok()?;
    let date = Date::from_calendar_date(year, month, number(day, 6, 8)?).ok()?;
    let clock = Time::from_hms(
        number(time, 0, 2)?,
        number(time, 2, 4)?,
        number(time, 4, 6)?,
    )
    .ok()?;
    Some(PrimitiveDateTime::new(date, clock).assume_utc())
}

/// `2026-12-26T10:15:03Z` for a time, in UTC.
fn iso(at: OffsetDateTime) -> String {
    let at = at.to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}

/// `at` in the PC's local time at that moment; UTC when the system does
/// not tell (Unix with several threads).
fn local(at: OffsetDateTime) -> OffsetDateTime {
    let offset = time::UtcOffset::local_offset_at(at).unwrap_or(time::UtcOffset::UTC);
    at.to_offset(offset)
}

/// Deletes the files of an interrupted run in `dir`: anything ending in
/// [`PARTIAL`] and the info files of dumps that do not exist.
fn remove_leftovers(dir: &Path) -> Result<(), Error> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let orphan = name
            .strip_suffix(INFO)
            .filter(|stem| parse_stem(stem).is_some())
            .is_some_and(|stem| !dir.join(format!("{stem}{DUMP}")).exists());
        if name.ends_with(PARTIAL) || orphan {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}
