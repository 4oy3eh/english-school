# server

The HTTP server of the platform (Axum on Tokio) and its database access
(sqlx on PostgreSQL).

| Item | Where | What it does |
|---|---|---|
| `router()` | `src/lib.rs` | Builds the application router with every route. |
| `AppState` | `src/lib.rs` | State shared by the handlers: the connection pool. |
| `db::Database` | `src/db.rs` | Connects to `DATABASE_URL`, or starts an embedded Postgres 18 (`postgresql_embedded`) with persistent data in `.data/`; `temporary()` starts a throwaway one for tests. |
| `db::migrate()` | `src/db.rs` | Applies `migrations/`, embedded in the binary with `sqlx::migrate!`. |
| `main` | `src/main.rs` | Sets up logging, starts the database, migrates, binds `SERVER_ADDR` (default `127.0.0.1:8080`), serves until Ctrl+C, stops the database. |

Routes:

| Route | Answer |
|---|---|
| `GET /health` | `ok` when the process serves requests and the database answers; `503` otherwise |

Configuration:

| Variable | Default | Meaning |
|---|---|---|
| `SERVER_ADDR` | `127.0.0.1:8080` | Listen address |
| `DATABASE_URL` | not set: embedded Postgres | Any external Postgres instead |
| `RUST_LOG` | `info` | Logging level |

The embedded Postgres is downloaded on first use to `~/.theseus/postgresql/`
and keeps its data and generated password in `.data/` (gitignored). If a
killed process left it running, the next start stops it first.

## Queries and migrations

- `migrations/`: one SQL file per migration, `NNNN_description.sql`, applied
  in order at start-up. An applied migration is never edited; add a new one.
- `query!`-style macros check SQL against the schema at compile time, from the
  offline data in `/.sqlx/` (`SQLX_OFFLINE=true` in `/.cargo/config.toml`).
  After changing a query or a migration run `mise run db-prepare` and commit
  `.sqlx/`; the gate (`db-prepare-check`) fails when it is out of date.

## Tests

- Unit tests next to the code (`src/`): no database needed.
- `tests/database.rs`: starts a throwaway embedded Postgres, applies the
  migrations and checks `/health` against it. The first run downloads Postgres.
