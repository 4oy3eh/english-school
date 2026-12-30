# dev-db

A development tool, not shipped: `dev-db <command> [args...]` starts a
throwaway embedded Postgres 18, applies the server's migrations
(`crates/server/migrations/`, read at run time), runs the command with
`DATABASE_URL` pointing at it, stops the database, deletes its data and exits
with the command's status.

Each run keeps its database in its own folder, `run-<process id>`, under
`english-school-dev-db` in the temp folder, and holds a lock on it while it
runs. A killed run (mise stopping a task when a sibling fails, a closed
terminal, a time limit) cannot clean up, and its Postgres keeps running: the
next run finds the folders whose lock is free, stops their Postgres with
`pg_ctl` and deletes them. Before this, each run used a new `.tmp*` folder,
and killed runs left whole clusters there, about ten thousand files each,
which Windows Defender kept scanning.

One `initdb` or `pg_ctl` call may take up to 3 minutes, as in the server
(`crates/server/src/db.rs`): `initdb` takes about 6.5 s on a quiet Windows PC
and far longer next to the gate's tests and builds. The limit only bounds a
hang.

The command does not get the variables `cargo run` sets for this package
(`CARGO_MANIFEST_DIR`, `CARGO_PKG_*`): a `cargo` run under it would see them
as changed and rebuild `ring` and every crate above it, and the next `cargo`
outside would rebuild them back.

It backs these mise tasks:

| Task | Command |
|---|---|
| `mise run db-prepare` | `cargo sqlx prepare --workspace` — regenerate `.sqlx/` |
| `mise run db-prepare-check` | the same with `--check` — part of the gate |
| `mise run rust-test` | `cargo test --workspace` — one Postgres for every integration test |
| `mise run web-e2e` | `pnpm run e2e` — the server of the end-to-end tests on it |

It does not depend on the `server` crate on purpose: the server's queries
compile only from the offline data in `.sqlx/`, and producing that data is
this tool's job. A new query would otherwise make the tool itself fail to
build.

| Item | Where | What it does |
|---|---|---|
| `main` | `src/main.rs` | Creates the run's folder, runs the command on its database, deletes the folder. |
| `run_with_database` | `src/main.rs` | Starts the database, migrates, runs the command, stops the database. |
| `settings` | `src/main.rs` | The database's settings in the run's folder, without the crate's kept temp folders. |
| `remove_dead_runs` | `src/main.rs` | Stops and deletes what killed runs left, warning about what it could not. |
| `Run` | `src/runs.rs` | A run's locked folder: its creation, the dead runs' cleanup, its removal. |
| `free_local_port` | `src/main.rs` | A free port on `127.0.0.1`: the crate's own pick binds `0.0.0.0` and wakes Windows Firewall. |
| `package_variables` | `src/main.rs` | The `cargo run` variables of this package, removed from the command's environment. |
