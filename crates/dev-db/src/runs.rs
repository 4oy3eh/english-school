//! The folders of dev-db's runs: one per run, all in one known folder, each
//! locked by its run while the run lives.
//!
//! A run that is killed (mise stopping a task when its sibling fails, a
//! terminal closed, a time limit) never deletes its database, and its
//! Postgres keeps running. The operating system releases the lock of a dead
//! process, so the next run finds such folders, stops their Postgres and
//! deletes them.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
};

/// Prefix of a run's folder name; the rest is the run's process id.
const RUN_PREFIX: &str = "run-";

/// File in each run's folder that its run keeps locked.
const RUN_LOCK: &str = "lock";

/// Postgres data folder in each run's folder.
const DATA: &str = "data";

/// Password file of the Postgres superuser in each run's folder.
const PASSWORD: &str = "pgpass";

/// File in the parent folder, locked while a run is created or the folders
/// of dead runs are deleted, so neither sees the other half-done.
const PARENT_LOCK: &str = "runs.lock";

/// The folder of this run, locked until [`Run::remove`].
pub struct Run {
    dir: PathBuf,
    lock: File,
}

impl Run {
    /// Creates and locks the folder of this run in `parent`.
    ///
    /// # Errors
    ///
    /// Fails when a folder or a lock file cannot be created or locked.
    pub fn create(parent: &Path) -> io::Result<Self> {
        fs::create_dir_all(parent)?;
        let _parent_lock = lock_parent(parent)?;
        let dir = parent.join(format!("{RUN_PREFIX}{}", std::process::id()));
        // A dead run with the same process id left it behind.
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir(&dir)?;
        let lock = File::create(dir.join(RUN_LOCK))?;
        lock.lock()?;
        Ok(Self { dir, lock })
    }

    /// The folder of this run.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The Postgres data folder of this run.
    pub fn data_dir(&self) -> PathBuf {
        self.dir.join(DATA)
    }

    /// The password file of this run's Postgres.
    pub fn password_file(&self) -> PathBuf {
        self.dir.join(PASSWORD)
    }

    /// Deletes the folders of the other runs in the parent folder whose
    /// process is gone, first stopping a Postgres that may still run on one
    /// with `stop(data_dir)`; returns the folders it could not delete, with
    /// why, and why their Postgres did not stop if it did not.
    ///
    /// A failed stop alone is not reported: a Postgres killed with its run
    /// leaves its pid file, and the folder is deleted all the same.
    ///
    /// # Errors
    ///
    /// Fails when the parent folder cannot be read or locked.
    pub fn remove_dead_runs(
        &self,
        stop: impl Fn(&Path) -> Result<(), String>,
    ) -> io::Result<Vec<(PathBuf, String)>> {
        let parent = self.dir.parent().unwrap_or(&self.dir);
        let _parent_lock = lock_parent(parent)?;
        let mut failures = Vec::new();
        for entry in fs::read_dir(parent)? {
            let dir = entry?.path();
            let is_run = dir
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(RUN_PREFIX));
            if !is_run || dir == self.dir || is_alive(&dir)? {
                continue;
            }
            let data = dir.join(DATA);
            let stopped = if data.join("postmaster.pid").exists() {
                stop(&data)
            } else {
                Ok(())
            };
            if let Err(error) = fs::remove_dir_all(&dir) {
                let why = match stopped {
                    Ok(()) => error.to_string(),
                    Err(not_stopped) => format!("{error}; its Postgres: {not_stopped}"),
                };
                failures.push((dir, why));
            }
        }
        Ok(failures)
    }

    /// Unlocks and deletes the folder of this run.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be deleted; the next run deletes it.
    pub fn remove(self) -> io::Result<()> {
        drop(self.lock);
        fs::remove_dir_all(&self.dir)
    }
}

/// Locks the parent folder until the returned file is dropped, waiting for
/// another run that holds it.
fn lock_parent(parent: &Path) -> io::Result<File> {
    let lock = File::create(parent.join(PARENT_LOCK))?;
    lock.lock()?;
    Ok(lock)
}

/// Whether the run of folder `dir` still holds its lock. A folder without a
/// lock file belongs to a run killed while it created the folder.
fn is_alive(dir: &Path) -> io::Result<bool> {
    let lock = match File::open(dir.join(RUN_LOCK)) {
        Ok(lock) => lock,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    match lock.try_lock() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run folder whose lock is not held, as a killed run leaves it.
    fn dead_run(parent: &Path, name: &str) -> PathBuf {
        let dir = parent.join(name);
        let data = dir.join(DATA);
        fs::create_dir_all(&data).unwrap();
        File::create(dir.join(RUN_LOCK)).unwrap();
        File::create(data.join("postmaster.pid")).unwrap();
        dir
    }

    #[test]
    fn a_dead_run_is_stopped_and_deleted_and_a_live_one_kept() {
        let parent = tempfile::tempdir().unwrap();
        let dead = dead_run(parent.path(), "run-1");
        let live = Run::create(parent.path()).unwrap();
        let other_in_parent = parent.path().join("run-2");
        fs::create_dir(&other_in_parent).unwrap();
        let held = File::create(other_in_parent.join(RUN_LOCK)).unwrap();
        held.lock().unwrap();
        let stopped = std::cell::RefCell::new(Vec::new());

        let failures = live
            .remove_dead_runs(|data| {
                stopped.borrow_mut().push(data.to_owned());
                Err("no such process".to_owned())
            })
            .unwrap();

        assert_eq!(failures, Vec::<(PathBuf, String)>::new());
        assert_eq!(stopped.into_inner(), [dead.join(DATA)]);
        assert!(!dead.exists());
        assert!(other_in_parent.exists());
        let live_dir = live.dir.clone();
        assert!(live_dir.exists());
        live.remove().unwrap();
        assert!(!live_dir.exists());
    }
}
