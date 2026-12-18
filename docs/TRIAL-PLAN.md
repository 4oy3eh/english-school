# Trial project plan

Goal: prove the stack in `DECISIONS.md` on one thin end-to-end slice before the
product is built on it. A teacher logs in, a student logs in and studies
flashcards scheduled by FSRS, the teacher opens a lesson room, and all of it
runs from one exe on a teacher's PC. After every step the rebuild time after
one edit ("edit + build", `docs/compile-times.md`) is measured.

Every step: its own branch and draft PR, conventional commits, `mise run check`
green, a README in new code folders, a CHANGELOG entry. A new gate check is
proven to fail once. A library not yet in `DECISIONS.md` gets a quality check
(the `research` skill) before it is added, and the verdict goes there.

## Status

Update this table in the PR that finishes a step.

| Step | State |
|---|---|
| 0 | Done (PR #2): baseline in `docs/compile-times.md`. |
| 1 | Done (PR #4); its compile-time row measured with step 0. The gate rebuilds sqlx on every run, see `docs/compile-times.md`. |
| 2 | Done: login with sessions in Postgres; compile-time row in `docs/compile-times.md` (edit + build 6.3 s). |
| 3 | Done: OpenAPI from the handlers, orval hooks, login page, gate check `api-codegen-check`; orval read utoipa's OpenAPI 3.1 without problems. Edit + build 5.6 s. From now on only this number is measured (`docs/compile-times.md`). |
| 4 | Done: decks per topic, typed answers timed to the first correct letter, grades from `DECISIONS.md`, FSRS-7 (`fsrs` 7 has no burn any more). Edit + build 3.5 s. |
| 5a | Done: Cambridge exams imported from the old version as drafts, the teacher's preview with answers and Publish; files served with Range requests. Tagged Rust enums come out of utoipa and orval as discriminated unions. Edit + build 4.1 s. |
| 5b | Done: lesson rooms over WebSocket on published exams; two answer modes (shared, individual) and two control modes; snapshot after every change; answers recorded at a check with `mode = 'lesson'`. Edit + build 4.3 s. |
| 6 | Done: `mise run exe` builds `dist/english-school.exe` (feature `bundle`): Postgres 18.7.0 (pinned for every run) and the web app inside, data in `%LOCALAPPDATA%\EnglishSchool`, browser opened, clean stop on Ctrl+C or a closed window, licence notices at `/licenses/`. CI builds it on Windows and starts it on empty data and after a crash. 64 MB, first start 6 s. Edit + build 6.2 s (`main` 6.9 s the same day: a slower machine, not the step). |
| 7 | Replaced by a rule: edit + build over about 10 s after any step is fixed in that step. |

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

## Step 5a. Cambridge exams as content

Added when step 5 was planned: the owner's lessons run on Cambridge exams
(the teacher jumps between parts), so the room needs real content first.

- Tables `exams` → `exam_sections` (one stimulus each) → `exam_items`, and
  `exam_assets`; content kept as imported JSON, read through Rust enums
  that also describe the API.
- `server import-exam <file.json>` loads the old version's export (A2 Key,
  B1 Preliminary, Movers) as a **draft** with its pictures and recordings;
  the Cambridge papers are never committed (public repository).
- Teacher: list, preview of every section with the answers (the same
  component students will get), Publish. First item types: single choice,
  gap fill, matching; writing and colouring show a placeholder.
- Files served with Range support (`tower-http`), so the audio can seek.
- Done when tests cover import, preview, files with a Range request,
  publishing once, roles, and an import that fails without leaving
  anything behind.

## Step 5b. Lesson room over WebSocket

- The room runs a **published exam**: the teacher jumps between sections;
  play, pause and seek drive the section's recording for everyone.
- Two answer modes, chosen by the teacher (added when the step was
  planned): **shared**, one answer per question for the room, or
  **individual**, each student answers alone (a mock exam) and the room
  checks together.
- Axum WebSocket, authenticated by the session cookie; room state in memory,
  fan-out with `tokio::sync::broadcast`.
- Two control modes: teacher only, or everyone. Messages: play, pause, seek,
  pick an option, check. A reconnecting client gets a full state snapshot.
- Message types are one Rust enum registered as an OpenAPI component, so orval
  generates their TypeScript types too.
- Every answer is an event with `mode = 'lesson'` and the exam item it
  answers. Discussion mode only, no timer; the mock exam with a server
  timer is a later stage.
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

## Step 7. Compile times (a rule, not a step)

- Every step ends with `mise run compile-times` and its edit + build row in
  `docs/compile-times.md`. Clean builds and the gate are not measured: they
  matter for CI and a fresh checkout, not for the edit → build loop.
- Target: edit + build within about 10 s. If a step goes over it, find the
  cause with `cargo build --timings` and fix it in that step (less debug
  info, another linker, splitting the slow crate); record the fix in
  `DECISIONS.md`.
