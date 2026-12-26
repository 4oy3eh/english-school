# backup

Backups of the database (step 6.1a): `pg_dump` files in the data
directory, made every hour while the data changes and before every
migration, pruned by a retention rule, and the `restore` command. The
decisions and their sources are in `docs/DECISIONS.md`, "Backups (step
6.1)".

A dump is `<data_dir>/backups/english_school-<UTC time>-<kind>.dump`
(`pg_dump --format=custom`, gzip, owners and privileges left out, the
sessions table without its rows) with an info file of the same name ending
`.json`. A dump is good once both exist: the dump is written as
`*.partial`, then the info file, then the dump gets its name. Kinds:
`hourly`, `manual`, `before-migration-00NN` (the first migration about to
run), `before-restore`.

| Item | Where | What it does |
|---|---|---|
| `Backups` | `mod.rs` | The backups of one database: the folder, the tools, a lock so two dumps never run at once, the last failure. `open` creates the folder and deletes what an interrupted run left; `dump(pool, kind)` dumps, then prunes, with one log line either way; a failure is recorded in memory and in `backups/last-failure.json`, its partial files deleted, nothing pruned. `dump_before_migrations` dumps a database that has migrations applied and new ones to run; a failure is logged and the start goes on. |
| `Target` | `mod.rs` | Where `pg_dump`/`pg_restore` are and what they connect to: the embedded server's own binaries and password, or with `DATABASE_URL` the binaries in `PG_BIN_DIR` (the password left to libpq). The password goes in `PGPASSWORD`, never in the arguments; no console window, killed when dropped, 10 minutes at most. |
| `Info` | `mod.rs` | The info file: kind, start, size, SHA-256, last migration, Postgres version, WAL position and the rows of every table, taken in the snapshot the dump was made from. |
| `Kind`, `Listed`, `list`, `for_server` | `mod.rs` | The kinds and their labels; the dumps named by this app in a folder (other files left out); the server's backups, `None` (logged) when off. |
| `write`, `row_counts` | `dump.rs` | One dump: a repeatable-read transaction exports its snapshot, reads the WAL position, the migrations and the row counts, `pg_dump --snapshot` dumps the same snapshot; then the checksum and the info file. |
| `expired`, `Candidate` | `retention.rs` | Which dumps to delete, as a pure function: the newest regular (hourly or manual) dump of each of the latest 24 hours, 14 days and 12 months that have one (restic's rule: a gap does not count; local time), the newest 5 before a migration, the newest 3 before a restore, and always the newest of all. Tests: `retention_tests.rs`. |
| `run_forever` | `schedule.rs` | Wakes a minute after the start and then every 5 minutes; dumps when no good dump exists, or the newest is over an hour old by the wall clock and the WAL position moved since it. |
| `restore`, `Restored` | `restore.rs` | Replaces the database by a dump, with the server stopped: checks the info file when there is one (a dump made elsewhere, such as the exam server's, has none) and refuses a dump of migrations this app does not have; dumps the current database (`before-restore`); restores into `<name>_restoring` with `pg_restore --exit-on-error --no-owner --no-privileges`; checks every applied migration is this app's, unchanged, and the row counts match the info file; renames the current database to `<name>_replaced_<time>` (kept) and the restored one to `<name>`; moves `exam_assets_id_seq` past the highest exam file id on disk. A refused or failed restore drops `<name>_restoring` and leaves the database as it was. Tests: `tests/backup.rs`. |

Commands (`src/main.rs`):

| Command | What it does |
|---|---|
| `server restore <file>` | `restore` on the data directory's database; stop the server first. The next start applies the migrations the dump does not have yet, after a `before-migration` dump. |
| `server backups` | Lists the dumps, oldest first, with their size and whether the info file is there. |

## Emergency restore by hand

When the app itself cannot run, the same steps by hand, in a terminal in
`%LOCALAPPDATA%\EnglishSchool` (the exe's data) with the app closed:

1. Start its Postgres:
   `postgresql\18.7.0\bin\pg_ctl.exe start -D postgres -o "-p 5499"`.
   The password is in `pgpass`: `set /p PGPASSWORD=<pgpass`, and
   `set PGHOST=localhost`, `set PGPORT=5499`, `set PGUSER=postgres`.
2. `postgresql\18.7.0\bin\createdb.exe english_school_restoring`, then
   `postgresql\18.7.0\bin\pg_restore.exe --exit-on-error --no-owner --no-privileges -d english_school_restoring backups\<file>.dump`.
3. In `postgresql\18.7.0\bin\psql.exe -d postgres`:
   `ALTER DATABASE english_school RENAME TO english_school_replaced;` then
   `ALTER DATABASE english_school_restoring RENAME TO english_school;`.
4. `postgresql\18.7.0\bin\pg_ctl.exe stop -D postgres`, then start the
   app. If exam files were added after the dump, upload no new file before
   `SELECT setval('exam_assets_id_seq', <highest file number in assets>);`
   in `psql -d english_school`.
