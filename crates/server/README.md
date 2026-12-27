# server

The HTTP server of the platform (Axum on Tokio) and its database access
(sqlx on PostgreSQL).

| Item | Where | What it does |
|---|---|---|
| `router()` | `src/lib.rs` | Builds the application router with every route. |
| `openapi()` | `src/lib.rs` | The OpenAPI 3.1 document of the `/api` routes (utoipa). It comes from the same `OpenApiRouter` as the routes, so it cannot list a route the server does not serve. |
| `AppState` | `src/lib.rs` | State shared by the handlers: the connection pool, the flashcard scheduler, the exam files' directory, the open lesson rooms, the failed logins, the unknown test links, the classroom network and the AI providers; `AppState::new(pool, config, assets_dir)`. |
| `auth::Backend` | `src/auth.rs` | Login backend for `axum-login`: finds a user in `users` and checks the Argon2id hash on a blocking thread; an unknown username is checked against a dummy hash so it takes as long. |
| `auth::User`, `auth::Role` | `src/auth.rs` | A logged-in account and its role (`teacher` or `student`). |
| `auth::create_user()` | `src/auth.rs` | Creates an account; refuses an empty or taken username (case ignored) and a password under 8 characters. |
| `login::layer()` | `src/login.rs` | Session and login middleware: sessions in Postgres, cookie `HttpOnly` and `SameSite=Lax`, 30 days without a request ends a session. |
| `login::routes()` | `src/login.rs` | `/api/login`, `/api/logout`, `/api/me` with their OpenAPI operations (`#[utoipa::path]` on each handler). |
| `login::require()` | `src/login.rs` | The logged-in user if they have the given role; `401` without a session, `403` for another role. |
| `flashcards` | `src/flashcards/` | Decks, cards, reviews scheduled by FSRS; see its `README.md`. |
| `exams` | `src/exams/` | Cambridge exams: import as drafts, content versions, editing a draft, preview with answers, publish, pictures and recordings; see its `README.md`. |
| `assignments` | `src/assignments/` | Tests (step 3.1b): an exam given to chosen students in a window of time, its students' link (`winter-2026/a2-0900-green-apple`), and the students joining it; see its `README.md`. |
| `network` | `src/network/` | The classroom network (step 3.1c): a teacher opens the app on the PC's addresses without a restart, with a QR code of each; see its `README.md`. |
| `students` | `src/students/` | The teacher's "Students" section: student accounts and groups; see its `README.md`. |
| `throttle::LoginThrottle` | `src/throttle.rs` | After 10 failed logins in a row a username waits a minute from its last failure; in memory, per username (never per address), unknown usernames too; a teacher lifts the wait. |
| `link_throttle::LinkThrottle` | `src/link_throttle.rs` | After 20 lookups of test links that do not exist within an hour (sliding), a client address gets `429` on every link, also on one that exists, until the oldest miss is an hour old; in memory. |
| `client::ClientAddr`, `client::user_agent()` | `src/client.rs` | The client's address (the socket's peer; behind the local reverse proxy, a loopback peer, the right-most `X-Forwarded-For` address; the header is never trusted from another peer) and the User-Agent cut for the log. Needs the router served with `into_make_service_with_connect_info::<SocketAddr>()`. |
| `lessons` | `src/lessons/` | Live lesson rooms on published exams over a WebSocket; see its `README.md`. |
| `grading` | `src/grading/` | Marking answers by the answer key: gap fill, key word transformation, choice, B1 "choose one"; Cambridge's writing scales and the prompt of a writing job; see its `README.md`. |
| `results` | `src/results/` | Grading an attempt once its time stopped (at a submit, and by a sweep every minute), the answer events of an exam, and the teacher's results: a test's table, a student's work, marks by hand, CSV, writing marked by AI on its Cambridge scale (step 4.2a), feedback by skill written by AI and approved by the teacher (step 4.2b); see its `README.md`. |
| `ai` | `src/ai/` | The AI layer (step 4.1): jobs in Postgres, done by the first available provider in the teacher's order and passed on after a failure. Every call is logged. A Claude Code skill takes its jobs over HTTP. See its `README.md`. |
| `explanations` | `src/explanations/` | Explanations of items, first experiment (step 4.3): drafts by AI on random published items, marked satisfied or not and corrected by the teacher, the statistics of the marks, the approved texts in the preview; see its `README.md`. |
| `integrity` | `src/integrity/` | What the runner page records during an exam (step 3.4a): leaving the page, focus, answers, pastes, text that came in without typing; append-only, apart from grading; see its `README.md`. |
| `mcp` | `src/mcp/` | The MCP server at `/mcp` (`docs/MCP.md`): read-only tools for Claude Code on the same PC, signed in with the AI worker token, loopback only; see its `README.md`. |
| `backup` | `src/backup/` | Backups (step 6.1a): `pg_dump` files in `backups/` of the data directory every hour while the data changes and before every migration, pruned by retention, and the `restore` command; see its `README.md`. |
| `data_dir()` | `src/lib.rs` | Where the server keeps its data: `.data/` in development, `%LOCALAPPDATA%\EnglishSchool` in the exe. |
| `db::Database` | `src/db.rs` | Connects to `DATABASE_URL`, or starts an embedded Postgres (`POSTGRES_VERSION`, pinned in `.cargo/config.toml`) with persistent data in the data directory (`persistent(dir)` whatever `DATABASE_URL` says, for the backup tests); `temporary()` starts a throwaway one for tests run without `DATABASE_URL`; `embedded_settings()` gives the backups the server's binaries and password. |
| `db::migrate()`, `db::MIGRATOR` | `src/db.rs` | Applies `migrations/`, embedded in the binary with `sqlx::migrate!` (`MIGRATOR`, which a restore checks a dump's migrations against), and creates the session table (schema `tower_sessions`, owned by `tower-sessions-sqlx-store`). |
| `frontend` | `src/frontend.rs` | Exe only (feature `bundle`): the built web app (`web/dist`) embedded with `rust-embed`, served for every path no route answers; the app's own routes get `index.html`, unknown `/api` paths stay `404`. |
| `main` | `src/main.rs` | Sets up logging and runs a command (below). |

Commands:

| Command | What it does |
|---|---|
| `server` | Starts the database, dumps it when migrations are about to run on a database that has some applied (`backup`), migrates, gives every test in a window saved before links existed its link, binds `SERVER_ADDR`, serves until Ctrl+C or (Windows) until its console window is closed, stops the database. Deletes expired sessions every hour; grades the attempts whose time ran out at its start and every minute. Every 5 s it gives the waiting AI jobs to the configured API providers. At the first start it writes the AI worker token to the data directory. A minute after the start and then every 5 minutes it dumps the database when the newest dump is over an hour old and the data changed (off with `DATABASE_URL` unless `PG_BIN_DIR` is set). The exe opens the app in the browser after start. |
| `server create-user <username> <teacher\|student>` | Creates an account; reads the password as one line from stdin. There is no sign-up in the UI. With the embedded database stop the server first: both would use the same data directory. |
| `server import-exam <file.json>` | Imports an exam exported by the previous version as a draft, with the files from the `assets` folder next to it (copied to `assets/` in the data directory). Refuses an invalid file, a missing asset and an exam imported before. With the embedded database stop the server first. |
| `server restore <file>` | Replaces the database by a dump (`backup::restore`): checked, the current database dumped and kept under another name. Stop the server first. |
| `server backups` | Lists the dumps in the data directory, oldest first, with their size and whether their info file is there; needs no database. |
| `server openapi <path>` | Writes the OpenAPI document as JSON; needs no database. `mise run api-generate` calls it for `web/openapi.json`. |

Routes:

| Route | Answer |
|---|---|
| `GET /health` | `ok` when the process serves requests and the database answers; `503` otherwise |
| `POST /api/login` | JSON `{"username", "password"}`; `204` and a session cookie, `401` (the same for an unknown username and a wrong password), or `429` with `Retry-After` after 10 failures in a row |
| `POST /api/logout` | `204`; ends the session |
| `GET /api/me` | `{"username", "role"}` of the logged-in user; `401` without a session |
| `GET /api/cards/due[?deck_id=]` | Student: cards due now (one deck or all), at most 50, with the expected answer |
| `POST /api/cards/{id}/review` | Student: `{"answer", "response_ms", "total_ms"}`; records the event, returns `{"correct", "grade", "interval_days"}`; `404` for a card not in the student's decks |
| `GET /api/students`, `POST /api/students`, `…/{id}/password`, `…/{id}/lock` | Teacher: the students and their accounts; the routes are in `src/students/README.md` |
| `GET /api/groups`, `POST /api/groups`, `PUT`/`DELETE /api/groups/{id}` | Teacher: groups of students; see `src/students/README.md` |
| `GET`/`POST /api/assignments`, `PUT`/`DELETE /api/assignments/{id}`, `GET /api/assignments/exams` | Teacher: tests and the exams they may use; see `src/assignments/README.md` |
| `GET /api/my/assignments`, `POST /api/my/assignments/{id}/join` | Student: their tests and joining one; see `src/assignments/README.md` |
| `POST /api/ai/jobs/claim`, `…/{id}/result`, `…/{id}/failure` | The Claude Code skill, with the worker token: take a job, send its result or failure; see `src/ai/README.md` |
| `GET /api/explanations`, `POST …/drafts`, `PUT …/{job_id}/review`, `GET /api/exams/{id}/explanations` | Teacher: drafts of explanations, their marks and statistics, the approved texts of an exam; see `src/explanations/README.md` |
| `GET`/`PUT /api/ai/providers` | Teacher: the AI providers' order, on or off, and whether each is ready; see `src/ai/README.md` |
| `GET`/`PUT /api/network`, `GET /api/network/qr?ip=…` | Teacher: the classroom network switch, its addresses and their QR codes; see `src/network/README.md` |
| `GET /api/decks` | Teacher: their decks with students and card counts |
| `POST /api/decks` | Teacher: `{"title", "student_ids"}`; `201 {"id"}`, `422` for an empty title or an id that is not a student |
| `POST /api/decks/{id}/cards` | Teacher: `{"front", "back"}`; `201 {"id"}`, `404` for another teacher's deck |
| `GET /api/exams` | Teacher: every exam's current version with level, status and number of sections |
| `GET /api/exams/{id}` | Teacher: the current version (the draft when there is one) with its sections and items, answer key included, and its `problems`; `404` |
| `POST /api/exams/{id}/publish` | Teacher: `204`; `422` with the draft's problems, `409` when published already with no draft, `404` |
| `POST /api/exams/{id}/draft`, `PUT /api/exams/{id}/draft…` | Teacher: start a draft, then change it one field at a time; the routes are in `src/exams/README.md` |
| `GET /api/exams/{id}/assets/{name}` | Teacher, or a student in an open lesson on the exam: a picture or recording; `206` for a Range request, `404` |
| `POST /api/lessons` | Teacher: `{"exam_id", "student_ids", "control", "answer_mode"}`; `201 {"id"}` (the room runs the published version), `409` when nothing is published, `422` for no such exam, no students or a non-student |
| `GET /api/lessons` | Any user: the open rooms they may join |
| `GET /api/lessons/{id}/exam` | A member of the room: its exam; `403`, `404` once the room ended |
| `GET /api/lessons/{id}/ws` | A member of the room: the WebSocket (`ClientMessage` in, `ServerMessage` out); `401`, `403` (not a member, or another site's page), `404` |

The flashcard, exam, student and group routes answer `401` without a session and `403` to
the other role.

## API description (OpenAPI)

- Every `/api` handler has `#[utoipa::path]` (method, path, body, every
  status it answers) and is registered with `routes!` in an
  `OpenApiRouter`; request and response types derive `ToSchema`. Doc
  comments become descriptions in the document.
- After changing a handler, its types or its statuses run
  `mise run api-generate` and commit `web/openapi.json` and
  `web/src/api/generated/`; the gate (`api-codegen-check`) fails otherwise.
- `/health` is not in the document: it is a probe for people and scripts,
  not part of the API the web app calls.

The API accepts JSON only, so a cross-site HTML form cannot post to it; with
`SameSite=Lax` that covers CSRF while the SPA and the API share one origin.

Configuration:

| Variable | Default | Meaning |
|---|---|---|
| `SERVER_ADDR` | `127.0.0.1:8080` | Listen address |
| `DATABASE_URL` | not set: embedded Postgres | Any external Postgres instead |
| `RUST_LOG` | `info` | Logging level |
| `FLASHCARDS_HARD_FACTOR` | `2` | Correct but slower than this many medians: Hard |
| `FLASHCARDS_EASY_FACTOR` | `0.7` | Faster than this many medians (twice, on different days): Easy |
| `FLASHCARDS_MIN_TIMED_ANSWERS` | `20` | Timed answers a student needs before time counts |
| `FLASHCARDS_DISTRACTION_MS` | `60000` | Slower answers are no speed signal |
| `FLASHCARDS_NEW_DAY_HOURS` | `12` | Hours after which a review counts as another day |
| `FLASHCARDS_DESIRED_RETENTION` | `0.9` | Recall probability FSRS schedules for |

The embedded Postgres is downloaded on first use to
`~/.theseus/postgresql/<version>/` and keeps its data and generated password
in `.data/` (gitignored); the exams' pictures and recordings are in
`.data/assets/`. If a killed process left it running, the next start stops
it first.

## The exe (feature `bundle`)

`mise run exe` (`scripts/build-exe.sh`) builds `dist/english-school.exe` with
the feature `bundle`, which a normal build leaves off:

- `postgresql_embedded/bundled`: the Postgres archive is downloaded at build
  time and put into the binary; the first start unpacks it to
  `%LOCALAPPDATA%\EnglishSchool\postgresql\<version>\`, with Postgres's
  `COPYRIGHT` and `dependency-notices`.
- The data directory is `%LOCALAPPDATA%\EnglishSchool` (`data_dir()`), the
  same for every command of the exe (`english-school.exe create-user ...`).
- The web app is embedded (`frontend`), with the licence notices of the
  Rust crates and npm packages at `/licenses/rust.txt` and
  `/licenses/frontend.txt`.
- After start the default browser opens (`webbrowser`).

`mise run exe-smoke-test` starts the exe on empty data, checks the app, kills
it and starts it again; CI runs both on Windows.

## Queries and migrations

- `migrations/`: one SQL file per migration, `NNNN_description.sql`, applied
  in order at start-up. An applied migration is never edited; add a new one.
- `query!`-style macros check SQL against the schema at compile time, from the
  offline data in `/.sqlx/` (`SQLX_OFFLINE=true` in `/.cargo/config.toml`).
  After changing a query or a migration run `mise run db-prepare` and commit
  `.sqlx/`; the gate (`db-prepare-check`) fails when it is out of date.

## Tests

`mise run rust-test` runs them under `dev-db`: one throwaway Postgres for
the whole run, each integration test on a database of its own copied from a
template (`tests/test_database/`). A plain `cargo test` without
`DATABASE_URL` starts an embedded Postgres per test: right for one test from
an IDE, too slow for the suite.

- Unit tests next to the code (`src/`): no database needed.
- `tests/database.rs`: applies the migrations to an empty database (twice)
  and checks `/health` against it. The first run downloads Postgres.
- `tests/auth.rs`: login, wrong password, `401` without a session, logout and
  `create_user` refusals.
- `tests/flashcards.rs`: a teacher makes a deck and a card, a student reviews
  it (right and wrong), due cards of one deck, and each role kept to its own
  routes.
- `tests/exams.rs`: a made-up exam imported, previewed with its answers,
  its files served (with a Range request), published once; students
  refused; a broken import stores nothing and a second import is refused.
- `tests/exam_versions.rs`: a draft changed one field at a time and
  keeping unknown fields; sections and items added, removed and reordered;
  a draft with problems refused; a published exam edited into version 2
  while an answer keeps pointing to version 1; a copy with its own files.
- `tests/lessons.rs`: a real server on a local port and WebSocket
  clients: the teacher's pause reaches a student, control by mode,
  reconnecting gets the current state, strangers and other sites refused,
  a check records each student's answer, a shared answer, opening rules,
  and room members' access to the exam and its files.
- `tests/assignments.rs`: a test of the published made-up exam made,
  listed and refused for each wrong field; an assigned student joins once,
  a student not assigned is refused; joining only inside the window of a
  published exam; what a test someone joined keeps.
- `tests/grading.rs`: a submit grades every item and writes the answer
  events, a run twice grades once, the sweep waits for the saves on the
  way, a reopened attempt is graded again.
- `tests/results.rs`: the table waiting then marked, a mark by hand that
  corrects its event and holds until the answer changes, the key's mark
  back, refusals, the work with its keys, the CSV.
- `tests/integrity.rs`: events sent twice kept once in the page order,
  only the attempt's student and its exam's items, events after a submit,
  no change or removal, an attempt full of events.
- `tests/exam_fixture/`: the made-up exam of the exam, lesson and test
  tests; `tests/assignment_fixture/` a test of it; `tests/attempt_fixture/`
  an attempt started, answers saved by prompt, a reopen.
- `tests/common/`: the shared start of an app (a database of its own, a
  teacher and two students, its own assets directory) and its requests.
- `tests/test_database/`: `TestDatabase`, a test's own database: on the
  server of `DATABASE_URL` a copy of a template migrated once per test
  binary (`CREATE DATABASE … TEMPLATE`), dropped at `stop`; without it an
  embedded Postgres of its own.
