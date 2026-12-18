# Trial project plan

Goal: prove the stack in `DECISIONS.md` on one thin end-to-end slice before the
product is built on it. A teacher logs in, a student logs in and studies
flashcards scheduled by FSRS, the teacher opens a lesson room, and all of it
runs from one exe on a teacher's PC. Compile time is measured at every step.

Every step: its own branch and draft PR, conventional commits, `mise run check`
green, a README in new code folders, a CHANGELOG entry. A new gate check is
proven to fail once. A library not yet in `DECISIONS.md` gets a quality check
(the `research` skill) before it is added, and the verdict goes there.

## Status

Update this table in the PR that finishes a step.

| Step | State |
|---|---|
| 0 | In progress. Branch `perf/compile-times-baseline` (draft PR) has the benchmark (`mise run compile-times`) and `docs/compile-times.md`. Measure on 2026-12-19 on AC power with the OLED idle screen saver off, fill the table, add the CHANGELOG entry, mark the PR ready. Measure on that branch before updating it from `main`, so the baseline is the skeleton. |
| 1 | Built in branch `feat/postgres-sqlx` (draft PR). Left: its compile-time row, measured on 2026-12-19 right after the step 0 baseline, under the same conditions. A server left running by a killed process is already stopped at start (planned for step 6, needed for development now). |
| 2–7 | Not started. |

## Step 0. Baseline compile times

- Measure on the current skeleton: clean debug build, clean release build,
  incremental build after editing one handler, incremental `cargo check`,
  `mise run check` locally and in CI. Same machine, median of three runs;
  `cargo build --timings` for the per-crate report.
- Results go to `docs/compile-times.md`, one row per step, so each step's cost
  is visible.

## Step 1. Postgres and sqlx

- `sqlx` with Postgres; migrations embedded with `sqlx::migrate!`.
- `postgresql_embedded` starts Postgres for development and tests (download
  mode); a set `DATABASE_URL` uses any external Postgres instead.
- sqlx offline data (`.sqlx/`) committed, `SQLX_OFFLINE=true` in the gate, new
  gate check `cargo sqlx prepare --check` (sqlx-cli pinned in `mise.toml`).
- Done when `/health` checks the database and an integration test starts its
  own database and runs the migrations.

## Step 2. Login

- axum-login, tower-sessions with the Postgres store, Argon2 password hashes.
- Roles `teacher` and `student`; the first teacher is created with
  `server create-user`, no sign-up in the UI.
- Cookie `HttpOnly`, `SameSite=Lax`; the SPA and the API share one origin.
- Done when tests cover login, wrong password, 401 on a protected route and
  logout.

## Step 3. Generated hooks (orval)

- utoipa and `utoipa-axum` build the OpenAPI document from the handlers;
  `server openapi` writes `web/openapi.json`.
- orval generates TanStack Query hooks into `web/src/api/generated/`, never
  edited by hand; TanStack Query and Router added; the login page uses them.
- New gate check: regenerate and `git diff --exit-code`.
- Risk to check early: utoipa emits OpenAPI 3.1, where orval has open issues.

## Step 4. Flashcards on FSRS

- Tables: decks, cards, card state (stability, difficulty, due) and
  `answer_events` (who, which word, correct, `response_ms`, `mode`).
- Grades from correctness and response time as in `DECISIONS.md` ("Flashcard
  grades"); factors in configuration; no timer in the UI.
- API: `GET /api/cards/due`, `POST /api/cards/{id}/review`. Cards are created
  by the teacher by hand; generated decks and draft → preview → published are
  out of scope.
- Risk: the `fsrs` crate pulls the burn ML framework for its optimizer; the
  compile-time row of this step shows the cost and whether features can trim
  it.

## Step 5. Lesson room over WebSocket

- Axum WebSocket, authenticated by the session cookie; room state in memory,
  fan-out with `tokio::sync::broadcast`.
- Two control modes: teacher only, or everyone. Messages: play, pause, seek,
  pick an option, check. A reconnecting client gets a full state snapshot.
- Message types are one Rust enum registered as an OpenAPI component, so orval
  generates their TypeScript types too.
- Every answer is an event with `mode = 'lesson'`. Discussion mode only, no
  timer; the mock exam with a server timer is a later stage.
- Done when an integration test with two clients shows that the teacher's
  pause reaches the student and that a student cannot control a teacher-only
  room.

## Step 6. One exe

- `postgresql_embedded` with the `bundled` feature puts the Postgres archive
  into the binary; data in `%LOCALAPPDATA%\EnglishSchool`; Postgres listens on
  localhost only, stops on a clean exit, and a stale `postmaster.pid` is
  handled at start.
- The built frontend is embedded too (crate chosen after a quality check).
- Check: the archive is downloaded at build time (CI needs network), the
  Postgres licence text ships with the exe.
- Done when `english-school.exe` on a clean Windows machine starts, opens the
  browser and runs the whole slice; exe size and cold start time recorded.

## Step 7. Compile-time report

- Summary table across steps and the heaviest crates from `--timings`.
- Experiments driven by the numbers: `SQLX_OFFLINE` on and off, queries in a
  separate crate, `debug = "line-tables-only"`, another linker.
- Target: an incremental build after editing a handler within about 10 s. If
  it is slower, pick a fix from the list and record it in `DECISIONS.md`.
