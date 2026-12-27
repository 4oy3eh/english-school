# dev-db

A development tool, not shipped: `dev-db <command> [args...]` starts a
throwaway embedded Postgres 18, applies the server's migrations
(`crates/server/migrations/`, read at run time), runs the command with
`DATABASE_URL` pointing at it, stops the database and exits with the command's
status.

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
| `main` | `src/main.rs` | Starts the database, migrates, runs the command, stops the database. |
| `free_local_port` | `src/main.rs` | A free port on `127.0.0.1`: the crate's own pick binds `0.0.0.0` and wakes Windows Firewall. |
| `package_variables` | `src/main.rs` | The `cargo run` variables of this package, removed from the command's environment. |
