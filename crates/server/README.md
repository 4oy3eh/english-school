# server

The HTTP server of the platform (Axum on Tokio) and its database access
(sqlx on PostgreSQL).

| Item | Where | What it does |
|---|---|---|
| `router()` | `src/lib.rs` | Builds the application router with every route. |
| `AppState` | `src/lib.rs` | State shared by the handlers: the connection pool. |
| `auth::Backend` | `src/auth.rs` | Login backend for `axum-login`: finds a user in `users` and checks the Argon2id hash on a blocking thread; an unknown username is checked against a dummy hash so it takes as long. |
| `auth::User`, `auth::Role` | `src/auth.rs` | A logged-in account and its role (`teacher` or `student`). |
| `auth::create_user()` | `src/auth.rs` | Creates an account; refuses an empty or taken username (case ignored) and a password under 8 characters. |
| `login::layer()` | `src/login.rs` | Session and login middleware: sessions in Postgres, cookie `HttpOnly` and `SameSite=Lax`, 30 days without a request ends a session. |
| `login::routes()` | `src/login.rs` | `/api/login`, `/api/logout`, `/api/me`. |
| `db::Database` | `src/db.rs` | Connects to `DATABASE_URL`, or starts an embedded Postgres 18 (`postgresql_embedded`) with persistent data in `.data/`; `temporary()` starts a throwaway one for tests. |
| `db::migrate()` | `src/db.rs` | Applies `migrations/`, embedded in the binary with `sqlx::migrate!`, and creates the session table (schema `tower_sessions`, owned by `tower-sessions-sqlx-store`). |
| `main` | `src/main.rs` | Sets up logging and runs a command (below). |

Commands:

| Command | What it does |
|---|---|
| `server` | Starts the database, migrates, binds `SERVER_ADDR`, serves until Ctrl+C, stops the database. Deletes expired sessions every hour. |
| `server create-user <username> <teacher\|student>` | Creates an account; reads the password as one line from stdin. There is no sign-up in the UI. With the embedded database stop the server first: both would use `.data/`. |

Routes:

| Route | Answer |
|---|---|
| `GET /health` | `ok` when the process serves requests and the database answers; `503` otherwise |
| `POST /api/login` | JSON `{"username", "password"}`; `204` and a session cookie, or `401` (the same for an unknown username and a wrong password) |
| `POST /api/logout` | `204`; ends the session |
| `GET /api/me` | `{"username", "role"}` of the logged-in user; `401` without a session |

The API accepts JSON only, so a cross-site HTML form cannot post to it; with
`SameSite=Lax` that covers CSRF while the SPA and the API share one origin.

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
- `tests/auth.rs`: login, wrong password, `401` without a session, logout and
  `create_user` refusals, each on its own throwaway Postgres.
