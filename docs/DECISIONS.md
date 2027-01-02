# Decisions and roadmap

Decisions taken while planning the rewrite (December 2026), with the reasons
and the sources they rest on. Newest decisions win; a reversed decision is
edited here, not left standing.

## Product

- One school. A research project on bringing AI into a school's daily
  work, and a portfolio: it is not for sale and never was (owner,
  2026-12-24; an earlier note that it would be sold to other schools was a
  misunderstanding). Data-protection work (GDPR) comes later.
- The teacher's PC is the server (owner, 2026-12-24); no always-on server is
  planned yet. Same binary and the same database engine if one comes.
- Every exam and test, whatever its licence (Cambridge and other
  publishers, our own, AI-generated, IQ tests), with its recordings and
  pictures, raw sources and student history, lives in the private
  repository `4oy3eh/english-school-content`, cloned next to
  this one as `../english-school-content` on every computer, so the owner
  can work on several PCs (owner, 2026-12-24). This repository stays public
  for the portfolio (owner, 2026-12-24: on GitHub Free a private repository
  loses branch protection, and CI would count against 2000 minutes a
  month). Recordings, PDFs and other big binaries in the content repository
  are stored with Git LFS (free quota: 10 GiB of storage and 10 GiB of
  downloads a month). Claude reaches the content through
  `permissions.additionalDirectories` in `.claude/settings.json`. It is also
  the import folder of step 2.2. The old version's public repository no
  longer ships its exams (`deploy/fixtures` removed with a note, history
  kept: the owner sees nothing to hide in the sample tests).
- Student history is in the teacher's personal ChatGPT account, one project
  per class. ChatGPT's export covers the whole account and does not mark
  which project a chat belongs to, so the first route is a prompt pasted
  into each class's project that answers with one JSON per student (level,
  words, topics, tasks, typical mistakes); the export is the fallback. The
  JSON goes to `students/` in the private repository (owner, 2026-12-24;
  [export help](https://help.openai.com/en/articles/7260999-how-can-i-export-my-data-from-chatgpt),
  [no export by project](https://community.openai.com/t/exporting-chatgpt-history-can-you-please-add-exporting-by-projects-option/1387508)).
- The previous Python version (`../EnglishSchoolLiza`) stays as it is; its
  test data may be wiped.
- The repository is public, the code is not open source: no licence is
  granted, all rights reserved. MIT was rejected because it lets anyone sell
  the code, competitors included; FSL-1.1 (non-compete, turns into MIT after
  two years) stays an option if we ever want to open it.
- `main` is protected on GitHub: changes only through a pull request, the
  `check` job must pass on a branch that is up to date with `main`, no force
  pushes or deletions, the rules apply to admins too.

## Roadmap (not built yet)

- **Live lessons.** The main lesson is a Cambridge exam: the teacher picks
  it and jumps between its parts, in two modes: teacher-only control, or
  everyone can play/pause, pick an option and check. No timer, unlike the
  real exam. Explanations are generated once by AI and approved by the
  teacher.
- **"Make a similar task"**: generate a new task of the same type and level,
  on a topic the teacher picks, modelled on a real exam task; it runs in a
  lesson like a real exam part, without a timer.
- **Homework** is the umbrella for grammar, Cambridge exams and flashcards,
  each separate. Mistakes in a lesson become suggested homework cards
  (approved by the teacher, then scheduled by FSRS), and the teacher sees
  what troubles each student: words or grammar rules.
- **Hotkey in the web UI** to flag a bug, a text problem or something unclear.
- **Student accounts**, online homework, statistics.
- **Own flashcards** (instead of paying for Quizlet): per-student spaced
  repetition, decks generated automatically from the student's weak words.
- **Weakness analysis** across homework and lessons: which skills and which
  words cause trouble; feeds the flashcards.
- **Content preview engine** for approving drafts (tested separately by the
  owner).

## Stack

| Area | Choice | Why |
|---|---|---|
| Backend | Rust, Axum | Compiler feedback suits AI-written code; Axum is the default Rust web framework (210M downloads/90 days). |
| Database | PostgreSQL 18 + sqlx 0.9 | SQL checked against the schema at compile time. sqlx: MIT/Apache-2.0, 72.9M downloads/90 days, 0.9.1 released 2026-11-18 (crates.io, 2026-12-18). |
| Running Postgres | `postgresql_embedded` by default (dev, tests, teacher's PC); any Postgres via `DATABASE_URL` (Docker, the future server) | Development runs exactly what ships in the exe, no Docker Desktop/WSL2 needed. Crate: Apache-2.0/MIT plus the PostgreSQL Licence, regular releases (0.22.0 on 2026-10-21, 4.0M downloads/90 days), Postgres 18/19 builds for Windows x64; 0.22 uses sqlx 0.9, so one sqlx in the tree; risk: one maintainer, but it is a thin layer we could rewrite. |
| Frontend | React + TypeScript, Vite, TanStack Router/Query | Common 2026 default for an SPA. |
| API types | utoipa → OpenAPI → orval (TanStack Query hooks) | Codegen from widely used tools instead of a young framework. |
| Spaced repetition | `fsrs` crate (FSRS, used by Anki) | Quality checked: Anki uses it, active, BSD; data under "Flashcards (trial step 4)". |
| Background jobs | apalis (Postgres) | Stable 1.x, frequent releases. |
| Auth | in-app (axum-login) first, school SSO via OIDC later | An external identity server is too heavy for a teacher's PC. |
| Speech recognition | Python worker (WhisperX) | No Rust equivalent; stays a separate process. |

Database details (trial step 1):

- TLS through rustls with ring, not native-tls: no OpenSSL on Linux and no
  cmake/nasm for aws-lc on Windows. The download of Postgres needs TLS anyway.
- `SQLX_OFFLINE=true` in `.cargo/config.toml`: every build, IDE and CI run
  checks queries against the committed `.sqlx/`, never a live database.
  `mise run db-prepare` regenerates it through `dev-db`, a separate crate
  because the server's queries do not compile without that data.
- sqlx-cli is built from source by mise (`postgres,rustls` features only);
  no prebuilt binary is published.
- Licence exceptions in `deny.toml`, per crate: the PostgreSQL Licence for
  the `postgresql_*` crates, CDLA-Permissive-2.0 for the Mozilla root
  certificates (`webpki-roots`, `webpki-root-certs`). Both only ask to keep
  the licence text, which the exe ships (trial step 6, see "One exe").

Login details (trial step 2):

- Libraries, checked on 2026-12-18 (crates.io, GitHub). All MIT; the three
  session crates have one main maintainer (maxcountryman: 159 of 226, 216 of
  275 and 39 of 82 commits), the named risk. A failing store is about 80
  lines of our own (one trait).
  - `axum-login` 0.19.0 (2026-11-21), 806k downloads/90 days, axum 0.8.
  - `tower-sessions` 0.15.0 (2026-02-01), 1.76M downloads/90 days.
  - `tower-sessions-sqlx-store` 0.16.0 (2026-11-11), 261k downloads/90 days,
    already on sqlx 0.9, so one sqlx in the tree. It turns on sqlx's default
    features (`any`, `json`); the step's compile-time row shows the cost.
  - `password-auth` 2.0.0 (RustCrypto, MIT/Apache-2.0, 236k downloads/90
    days) over `argon2` 0.6 (41.7M): two functions, Argon2id with safe
    defaults; the axum-login examples use it.
- Sessions live in Postgres, not memory: they survive a restart of the
  teacher's PC. A session ends after 30 days without a request (the owner's
  choice); it is saved on every request so that activity extends it.
- The cookie is `HttpOnly` and `SameSite=Lax` but **not `Secure`**: students
  reach the teacher's PC over plain HTTP on the school network, where a
  `Secure` cookie is never sent. Turn it on with HTTPS on the always-on
  server.
- CSRF: the API accepts JSON only (a cross-site form cannot send it without a
  CORS preflight), plus `SameSite=Lax`; no CSRF token while the SPA and the
  API share one origin.
- Accounts are created by `server create-user`; the password is read from
  stdin (visible while typing; hiding it would need another crate). Minimum
  8 characters (NIST SP 800-63B).

API types (trial step 3):

- Libraries, checked on 2026-12-18 (crates.io, npm, GitHub API).
  - `utoipa` 6.0.0 (2026-09-23, MIT/Apache-2.0), 29.7M downloads/90 days,
    4.2k stars, 269 open issues. One maintainer wrote 646 of 837 commits
    (77 %), 4 people have 10+: the named risk, see below. Emits OpenAPI 3.1
    by default (3.2 on request).
  - `utoipa-axum` 0.3.0 (same repository), 7.1M downloads/90 days, needs
    axum ^0.8.4 and utoipa ^6.
  - `orval` 8.54 (2026-12-17, MIT), 5.6M downloads/week, releases every few
    days, 30 people with 10+ commits, 21 open issues.
  - `@tanstack/react-query` 5.108 (MIT), 100M downloads/week;
    `@tanstack/react-router` 1.171 (MIT), 35M downloads/week.
- The OpenAPI 3.1 risk of the plan: orval converts every input to 3.1
  internally since September 2026 (orval PRs #4115, #4154) and no open
  issue names 3.1. Tried on our document: orval generates it, `tsc` with
  `strict` and `noUncheckedIndexedAccess` passes.
- The routes and the document come from the same `OpenApiRouter`, so the
  document cannot list a route the server does not serve. The generated
  files are committed and the gate regenerates and diffs them
  (`api-codegen-check`), so a handler change without regeneration fails.
- orval's `fetch` client resolves every status as a value; the pages check
  the status at run time, because a 500 the document does not list also
  resolves (see `web/src/api/README.md`).
- pnpm 12 asks what each new dependency may do during install and fails on
  an unanswered request. Denied: the esbuild build script (pulled in by
  orval; esbuild works from its platform package without it) and the agent
  skills shipped in `@tanstack/react-router`. Reasons in
  `web/pnpm-workspace.yaml`.

Fragile parts of the API chain (server → `openapi.json` → orval → hooks)
whose cause is hard to find, plus the one strategic risk. Breaks with a
clear message are left out: a new axum (cargo names it), a newer orval
(the gate shows the diff and the command), a pnpm permission (the error
names the package). The committed `web/openapi.json` is the contract
between the halves: any replacement of either side must produce or accept
the same file, and the gate's diff proves it.

| Part | How it breaks | Where to look | Way out |
|---|---|---|---|
| `utoipa` (one main maintainer) | Abandoned, or a release breaks the derives. | `cargo update -p utoipa` diff of `web/openapi.json`. | Pin the last good version; the derives keep working on a fixed Rust edition. If it must go: build the document with our own small builder over `serde_json` (only paths, schemas, statuses: what `web/openapi.json` shows), checked by the same gate diff. |
| 3.1 schemas the trial has not used yet | `Option<T>` (`type: [T, "null"]`, step 4) or a Rust enum with data (`oneOf`, step 5a) comes out as `unknown` or a loose type. Both checked and fine; a new kind of schema can still fail. | The new type in `generated/api.ts`, right after the first such field. | Check the generated type when such a field first appears; fix with `#[schema(...)]` attributes on the Rust side, never by editing the generated file. |
| Undocumented statuses | A 500 resolves as a value the types do not list, a page assumes success and reads `data`. | The page's status checks. | Check the status at run time (done in both pages). If it repeats: an orval `mutator` (our own `fetch` wrapper, about 30 lines) that throws on statuses the document does not list. |
| Gate order | A new gate task reads `web/src` while orval empties `src/api/generated/`: random "file not found" failures. | Which task failed, and whether it has `wait_for`. | Give the new task `wait_for = ["api-codegen-check"]` in `mise.toml`, as the web tasks, typos and secrets have. |

Flashcards (trial step 4):

- `fsrs` 7.0.0 (2026-11-10, BSD-3-Clause), 161k downloads/90 days, 481
  stars, last commit 2026-12-16; the top six contributors have 25 to 187
  commits each (Anki's author among them). 7.0 implements FSRS-7 and
  removed the burn ML framework (fsrs-rs PR #447): its tree is ndarray,
  rayon, wide and rand, all permissive, so the step's compile-time risk did
  not appear. FSRS-7 adds a third state value, `stability_fast`, stored in
  `card_states`.
- Answers are typed and checked by the server (case and extra whitespace
  ignored). Response time is the time to the **first correct letter**, the
  owner's choice: typing speed then barely counts. The page measures it,
  so it gets the expected answer with the card. The time to sending is
  stored too, so the two can be compared later.
- A deck is a topic given to chosen students; a student studies one deck or
  all of them. Students' cards are per deck, the memory state per student.
- Grades as in "Flashcard grades" below, with two readings: the median is
  per student (one card type so far), and "another day" is 12 hours since
  the previous review of the card (no time zone needed). All factors are
  `FLASHCARDS_*` variables (`crates/server/README.md`).
- Risk from step 3 checked: `Option<u32>` comes out of utoipa as
  `type: [integer, "null"]` and orval types it `number | null`.
- Teachers type cards, so they are published at once; generated cards will
  go through draft → preview → published.
- Further ideas (speech input, typo tolerance, other exercise types,
  experiments on what helps) are in `docs/IDEAS.md`.

Cambridge exams (trial step 5a, 2026-12-19):

- The owner's lessons run on Cambridge exams, so step 5 was split: 5a puts
  the exams in as content, 5b builds the lesson room on them.
- Content comes from the previous version's export (`deploy/fixtures` there:
  A2 Key 2022, B1 Preliminary 2022, Movers; 179 items, 113 of them single
  choice). Each section and item is stored as the imported JSON and read
  through Rust enums; fields not used yet stay in the database. Supported
  first: single choice, gap fill, matching; writing and colouring show a
  placeholder.
- An import is a draft; a teacher previews it with the answers and
  publishes it (domain rule 1). Exams belong to the school, so any teacher
  may publish one; who and when is recorded.
- The Cambridge papers are copyrighted and the repository is public: they
  are imported from outside the repository and never committed; tests use
  a made-up exam.
- Pictures and recordings are files in `.data/assets/`, named by their row
  id, not bytes in Postgres: a browser seeks in audio only when the server
  answers Range requests, and serving a file gives that.
- `tower-http` 0.6.11 (MIT) for `ServeFile`: 287M downloads/90 days, 100
  contributors, 8 with 10+ commits, the top one has 25 % of commits, last
  commit 2026-12-14. `ServeFile` answers single-range requests. Taken at
  0.6, the version `reqwest` already pulls in, so the tree keeps one copy;
  0.7.x (adds `If-Range`) when `reqwest` moves.
- Risk from step 3 checked: a Rust enum with data, tagged by serde
  (`#[serde(tag = "kind")]`), comes out of utoipa as `oneOf` and orval
  types it as a discriminated union. A variant with
  `#[serde(skip_deserializing)]` is dropped from the document, so the
  placeholder variant is plain and only made by `Item::parse`.

Lesson rooms (trial step 5b, 2026-12-19):

- Rooms live in memory (`Rooms` in `AppState`), as the plan says; a
  restart ends every lesson. One `broadcast` channel per room says
  "changed", and every connection sends its user a full snapshot of what
  they may see. Snapshots are small (one exam's answers), so no diffs and
  no message history: a reconnecting client is up to date with its first
  message.
- The owner's answer modes: **shared** (one answer per question, set by
  whoever has control) and **individual** (each student alone, a mock
  exam, then checked together); the teacher picks one when opening the
  room. Control (`teacher` or `everyone`) decides who switches sections,
  plays, pauses, seeks and checks; the teacher can change it during the
  lesson.
- Domain rule 2 says a lesson running a mock exam has the exam's server
  timer. The owner wants lessons without a timer, and the plan puts the
  timer in a later stage, so individual mode has none for now; the timed
  mock exam (and students moving through parts at their own pace) is
  left for that stage.
- A check records every student's answer of the section in
  `answer_events` with `mode = 'lesson'` and `exam_item_id`; no FSRS grade
  (exam items are not cards; mistakes becoming homework cards is on the
  roadmap). Response time runs from the section first being shown in the
  room to the last change of the answer.
- The WebSocket upgrade checks `Origin` against `Host`: browsers send the
  session cookie with a WebSocket opened by any site, and `SameSite=Lax`
  does not cover subdomains.
- `tokio-tungstenite` 0.30.0 (2026-07-11, MIT), 148M downloads/90 days,
  2.5k stars, 60 contributors, 3 with 10+ commits; the top one has 53 % of
  commits, last commit 2026-10-24. It is what axum's `ws` feature uses, at
  the same version, so the tests' client adds nothing to the tree. Risk:
  one main maintainer; axum would have to replace it, not us.

One exe (trial step 6, 2026-12-19):

- `mise run exe` builds `dist/english-school.exe`: the server with the
  Postgres archive and the built web app inside. Everything for it sits
  behind the cargo feature `bundle` (the owner's choice), so
  `cargo run -p server`, the tests and edit + build stay as they were.
  The exe keeps its data in `%LOCALAPPDATA%\EnglishSchool` (Postgres,
  its data and password, the exams' files); development keeps `.data`.
- **Postgres is pinned to one release**, `POSTGRESQL_VERSION = "=18.7.0"`
  in `.cargo/config.toml`, for development, tests and the exe. The
  `bundled` build script of `postgresql_embedded` 0.22 otherwise downloads
  the newest release, which could be a new major that cannot open our
  data. With an exact version (and always with `bundled`) the crate
  installs into the folder it is given without a version subfolder and
  skips the install when that folder exists, so `db.rs` sets
  `<root>/18.7.0` itself. The crate unpacks into a temporary folder and
  renames it, so an interrupted first start leaves nothing half
  installed (read in its source, 2026-12-19).
- The Windows console window is how a teacher stops the exe: closing it
  sends `CTRL_CLOSE_EVENT`, which the server handles like Ctrl+C. Tokio
  keeps the process alive while it shuts down (its handler thread waits),
  within the few seconds Windows allows; Postgres's fast stop needs about
  one. Not tested automatically: in Windows Terminal a script cannot close
  one console window safely.
- First measurements (this laptop, 2026-12-19): exe **64 MB** (Postgres
  archive 49.8 MB of it); first start on empty data **6 s** (unpack,
  `initdb`, migrations), start after a crash with Postgres left running
  **1 s**. CI's Windows job (below) prints the same numbers per run.
- CI builds the exe on `windows-latest` for every PR and push to main,
  starts it on empty data, kills it, starts it again and keeps the exe as
  a download for 14 days (the owner's choice). A macOS build is wanted
  later, not planned yet (`IDEAS.md`).
- Libraries, checked on 2026-12-19 (crates.io, GitHub):
  - `rust-embed` 8.14.0 (MIT), 25.7M downloads/90 days, releases in
    January, July, October and November 2026. The repository moved from
    GitHub to its author's own server, so contributors could not be
    counted. About 40 lines of ours serve it in axum (content type, cache
    headers, the app's start page for its own routes). Rejected:
    `memory-serve` (37.6k downloads/90 days, one main author: 62 of 76
    commits), `include_dir` and `axum-embed` (no release since 2024 and
    2023).
  - `webbrowser` 1.2.8 (MIT or Apache-2.0), 23.9M downloads/90 days,
    releases every few weeks; risk: one maintainer (368 of 436 commits),
    replaceable by `cmd /c start`. The `open` crate's own docs point to it
    for URLs.
  - `cargo-about` 0.9.3 (Embark Studios, MIT or Apache-2.0), 526k
    downloads/90 days, 3 people with 10+ commits, Windows binaries
    (pinned in `mise.toml`).
- **Licence notices** (the owner chose the full set): MIT, BSD and Apache
  ask for their notices in every copy we ship. `cargo-about`
  (`packaging/`) writes those of the Rust crates the Windows exe links,
  Vite's `build.license` those of the npm packages in the app; both are
  served at `/licenses/rust.txt` and `/licenses/frontend.txt`. The
  Postgres archive carries its own `COPYRIGHT`, `LICENSE` and
  `dependency-notices` (OpenSSL, ICU, libxml2 and others), unpacked next
  to Postgres. The npm notices also list the app's licences (all MIT
  today), the first step towards an npm licence gate.
  <https://github.com/EmbarkStudios/cargo-about>,
  <https://vite.dev/config/build-options>

Compile times (2026-12-18, after trial step 3):

- Only **edit + build** is measured after each step (the rebuild after one
  small edit, median of three, `mise run compile-times`); target about 10 s.
  Clean builds and the gate are no longer measured: they matter for CI and a
  fresh checkout, not for the edit → build loop, took about 20 minutes per
  step and were too noisy on the laptop to compare.
- Why: the Rust compiler performance survey 2025 names incremental rebuilds
  after a small edit as the main pain; the Rust project's 2026 "Fast Builds"
  goals aim at the same case. Over the target, `cargo build --timings` finds
  the slow crate and the Cargo guide "Optimizing Build Performance" lists
  the usual fixes (debug info, linker).
  <https://blog.rust-lang.org/2025/09/10/rust-compiler-performance-survey-2025-results>,
  <https://goals.rust-lang.org/2026/roadmap-fast-builds.html>,
  <https://doc.rust-lang.org/cargo/guide/build-performance.html>
- Trial step 7 (a compile-time report) is replaced by this rule.

Rejected: Java/Spring Boot (more runtime "magic" the compiler does not catch;
the user prefers Rust), Loco (small: about 210k downloads/90 days, minor
releases broke the API, SeaORM checks the schema only at runtime), PostgREST /
Supabase as the main backend (the value is in server logic), Quizlet clones
Quenti and Scholarsome (stale, AGPL), H5P (its own content format).

## Port of the old version (2026-12-20)

The plan and its sources are in `PLAN.md`; the owner's decisions:

- Everything the old version does is ported before new features, IQ tests
  included (last). Old results are not migrated.
- The exam (taken alone, graded) is split from the online lesson (run by a
  teacher). A lesson has two answer modes: **each alone** (a mock exam with
  the server timer) and **together** (answering in turn, then discussing).
- In "together" the teacher's screen shows names, the correct answer and
  the explanation; the class screen shows answers without names and never
  the answer or the explanation. Students may pick an answer to discuss.
- Content was real Cambridge exams only, generated tasks waiting for an
  eval. Replaced on 2026-12-24: tests may mix real tasks with tasks Claude
  writes, each approved by the teacher ("Mixed tests" below).
- Explanations are drafted by a Claude Code skill and approved by the
  teacher; first on random items, to learn their useful length and
  accuracy, then at the students' breakpoints, then live.
- AI goes through one layer with providers in a priority order the teacher
  sets in the admin: a Claude Code skill first, then OpenAI, Claude or
  Gemini APIs. Gemini is no longer the default (worse results for more
  money, the owner's experience); its client is ported because the code
  exists.
- Integrity (anti-cheat) is ported as telemetry and deterministic rules in
  the app; an LLM second opinion runs as a Claude Code skill, not in the
  app. A flag never changes a score.
- Exams from PDF stay a manual Claude Code task, later a skill. The report
  button for students comes when real students use the platform.

## Design system (step 1.1, 2026-12-20)

The rules for screens are in `DESIGN.md`; how they are built:

- **shadcn/ui on Base UI with Tailwind v4**, style `base-nova`, base colour
  neutral, one teal accent. The shadcn CLI copies the components into
  `web/src/components/ui/`; the code is ours from then on.
- Libraries, checked on 2026-12-20 (npm, GitHub), versions as installed:
  - `@base-ui/react` 1.10.0 (2026-12-18, MIT), 36.0M downloads/week,
    29 people with 10+ commits (the top one has 30 %). Taken.
  - `tailwindcss` and `@tailwindcss/vite` 4.3.5 (2026-11-06, MIT),
    202M and 78.6M downloads/week, 16 people with 10+ commits (top 52 %).
    Taken.
  - `tw-animate-css` 1.5.0 (MIT), 54.5M downloads/week, 2 people with 10+
    commits (top 73 %). Taken; risk: a small team, but it is CSS only.
  - `class-variance-authority` 0.7.1 (2024-11-26, Apache-2.0),
    93.1M downloads/week. Taken; risk: one maintainer (89 % of commits)
    and no release in two years, but it is tiny and stable.
  - `cn` 0.5.2 (MIT), 30.0M downloads/week, shadcn's package that replaces
    `clsx` + `tailwind-merge`. Taken with a risk: one maintainer (78 %),
    still 0.x, backed by shadcn.
  - `lucide-react` 1.94.0 (ISC per npm), 151.9M downloads/week, 13 people
    with 10+ commits (top 28 %). Taken: the icon library of the components.
  - `shadcn` CLI 4.24.1 (MIT), 19.1M downloads/week. Its `tailwind.css`
    (custom variants, animations) is imported by `index.css`, so it is a
    dependency, not a dev one.
  - `@fontsource-variable/geist` 5.3.1 (OFL-1.1). A font licence: bundling
    the font in sold software is allowed as long as its notice ships with
    it and the font is not sold on its own. Geist has full Cyrillic,
    Ukrainian і ї є ґ included; 76 KB in five subsets, of which a page
    downloads only those its text needs (Latin and Cyrillic: 69 KB). The notice
    ships in `/licenses/frontend.txt`: the font is imported from
    `main.tsx`, because Vite's `build.license` lists only packages in the
    JS bundle, not those pulled in by CSS `@import`.
  - The packages imported only from `index.css` (`tailwindcss`,
    `tw-animate-css`, `shadcn`) get their notices into the same file from
    a small Vite plugin (`web/cssLicenses.ts`) that reads each package's
    LICENSE from `node_modules` during the build.
  - Rejected: `next-themes` (made for Next.js, only for a dark mode); a
    small module of ours sets `data-theme` (`web/src/theme/`).
- **Interface languages with Lingui 6** (the owner's choice): English as
  the source text in the code, no keys; Ukrainian and Russian in PO
  catalogs (`web/src/locales/`); ICU plurals through `Intl.PluralRules`,
  so Ukrainian and Russian get one, few, many and other. About 4.3 KB of
  runtime. Checked on 2026-12-20, versions as installed:
  - `@lingui/core`, `@lingui/react`, `@lingui/cli`, `@lingui/vite-plugin`
    and `@lingui/format-po` 6.13.0 (2026-12-11, MIT); `@lingui/core`
    3.5M downloads/week, 13 people with 10+ commits (the top one has 62 %
    over the project's history).
  - `@lingui/native-tools` 0.2.1 (2026-12-09, MIT, same repository),
    1.2M downloads/week: the SWC (Rust) transform of the macros inside the
    Vite plugin (`macroTransform`) and the extractor, so the app has no
    Babel config. Still 0.x; `@lingui/cli` keeps Babel in the dev
    dependency tree for `compile` until Lingui's next major.
  - The language: the saved choice (`localStorage`), else the first of the
    browser's languages we have, else English; `<html lang>` follows it.
  - Two gates: `i18n-sync` (`lingui check sync --clean`: the catalogs are
    what `lingui extract --clean` would write) and `i18n-missing`
    (`lingui check missing`: no Ukrainian or Russian string left empty).
    The PO origins carry no line numbers, so moving a line does not
    change the catalogs.
- **A lint for untranslated interface text**: `no-unlocalized-strings` of
  `eslint-plugin-lingui`, run by oxlint as a JS plugin (`jsPlugins` in
  `web/.oxlintrc.json`, oxlint's alpha support), so `mise run web-lint`
  covers it and no ESLint is needed: it worked on the first attempt. Only
  in `src/**/*.tsx`, off for the shadcn components; the ignores name
  technical strings (class names, ids, routes, the lesson room's message
  types, the languages' own names), each with its reason in the config.
  Checked on 2026-12-20: `eslint-plugin-lingui` 0.17.1 (2026-12-18, MIT,
  the Lingui organisation's repository), 628k downloads/week, 34 stars,
  9 open issues; 4 people with 5+ commits, the top one 48 of the human
  commits (dependabot has 25). Its dependencies `@typescript-eslint/utils`
  and `micromatch` are MIT. A dev dependency, never shipped. Risk: its
  peer range is TypeScript 5-6 and we have 7 (`pnpm peers check` reports
  it); the rule we use is the non-type-aware one, and the plugin already
  reads TypeScript's flags lazily for TypeScript 7.
- **Two themes from one token set.** The teacher theme is the base
  (compact, `base-nova` as it comes); `[data-theme="student"]` overrides
  `--spacing`, `--text-*`, `--radius` and the muted text colour. Tailwind
  v4 compiles `p-2` to `calc(var(--spacing) * 2)`, so the same class is
  larger for a student on purpose. shadcn ships compact and large looks as
  separate styles instead; one class set for both keeps the preview the
  student's view. The 44 px touch floor is a fixed `rem` in `index.css`,
  because `min-h-11` scales with the student spacing.
- **Light only.** The `.dark` tokens were removed; the `dark` variant stays
  bound to a `.dark` class that is never set, so the `dark:` classes in
  the components never follow the system setting.
- **Minimum browsers:** Chrome 111, Safari 16.4 (iOS 16.4), Firefox 128,
  what Tailwind v4 needs (oklch colours, `@property`, cascade layers);
  older phones get broken styling. The owner accepted this on 2026-12-20.
- **Playwright + axe on the main pages** (`mise run web-e2e`, in the
  gate; `web/e2e/README.md`). Every main page for the roles that use it,
  at 375 and 1440 px: its `h1` in the role's theme, no sideways scroll, no
  axe violation of WCAG 2.0, 2.1 and 2.2 A and AA. A failure lists each
  rule with the elements it hit (`color-contrast: h1`). No rule is
  excluded.
  - What runs: the real server, not `page.route` mocks. The debug
    `server` binary on a throwaway database: the whole Playwright run is a
    command of `dev-db`, which owns Postgres and forwards the exit code.
    Under Windows, Playwright's kill of a web server would orphan a
    Postgres the server had started itself; the config refuses to load
    without `DATABASE_URL`. The app is the production build (`dist/`)
    under `vite preview`, which forwards `/api` (WebSockets too) to the
    server through the dev server's proxy, its target read from
    `API_TARGET`. Ports 18080 (server) and 14173 (web), so a developer's
    `cargo run -p server` (8080) and `pnpm dev` (5173) keep running.
  - Seed in a setup project: the accounts and the made-up exam of the
    Rust tests through `server create-user` and `server import-exam`, the
    rest (publish, a deck with cards, an open lesson) through the API; one
    login through the page per role, saved as `storageState`.
  - Browser: Chromium's headless shell only (`--only-shell`), not cached
    in CI (Playwright's CI guide: restoring takes about as long as the
    download). About 40 s for `mise run web-e2e` on a warm Windows PC,
    the production build included.
  - Libraries, checked on 2026-12-20 (npm, GitHub), pinned exactly: the
    browser build belongs to the Playwright version.
    - `@playwright/test` 1.66.1 (2026-12-17, Apache-2.0, Microsoft),
      132M downloads/week. Taken.
    - `axe-core` 4.14.1 (2026-11-16, MPL-2.0, Deque), 128M downloads/week,
      32 people with 10+ commits (the top one has 26 %), a release every
      one to two months. `@axe-core/playwright` 4.14.1 (MPL-2.0, same
      team), 31M downloads/week. Taken, with the licence exception below.
  - **Licence exception: axe-core is MPL-2.0**, outside our permissive
    list. Accepted because it is a dev dependency of the tests only: it
    is injected into the page under test by Playwright, never imported by
    `web/src`, so it is in neither the bundle nor the exe, and
    `/licenses/frontend.txt` (Vite's `build.license` and
    `web/cssLicenses.ts`) does not list it (checked on the build). MPL is
    a file-level copyleft triggered by distributing its files, and we
    distribute none of them. `cargo deny` checks Rust only.

<https://ui.shadcn.com/docs/installation/vite>,
<https://ui.shadcn.com/docs/changelog/2026-07-base-ui-default>,
<https://ui.shadcn.com/docs/theming>,
<https://tailwindcss.com/docs/compatibility>,
<https://openfontlicense.org/ofl-faq/>,
<https://lingui.dev/ref/vite-plugin>,
<https://lingui.dev/guides/custom-extractor#native-extractor>,
<https://playwright.dev/docs/ci#caching-browsers>,
<https://playwright.dev/docs/browsers#chromium-headless-shell>,
<https://github.com/dequelabs/axe-core-npm/tree/develop/packages/playwright>

## Agent tooling for UI (step 1.1, 2026-12-20)

Project MCP servers in `.mcp.json`, started through `mise` so they use the
pinned Node and pnpm on every OS (and Windows needs no `cmd /c` wrapper
for `npx`):

- **Playwright MCP** (`@playwright/mcp` 0.0.88, Microsoft, Apache-2.0):
  the browser for the `ui-review` skill. Checked on 2026-12-20: 41.2k
  stars, 13.6M downloads/week, a release every one to four weeks (30 in
  2026) plus daily alpha builds, 5 people with 10+ commits (the top one has
  40 %). Taken. Run headed (the owner may watch), `--isolated` (no saved
  profile, so roles do not leak into each other and parallel sessions do
  not clash), screenshots in the gitignored `.playwright-mcp/`. Renovate
  does not read `.mcp.json`: the version is bumped by hand.
  Not adopted yet: `@playwright/cli` (0.1.27, Apache-2.0, 2.2M
  downloads/week), which Microsoft's README suggests to coding agents as
  lighter than MCP (fewer tokens per step); worth a trial if screenshots
  through MCP fill the context.
- **shadcn MCP** (part of the `shadcn` CLI, MIT, shadcn-ui/ui with 131k
  stars): searches and views registry items. It looks for `components.json`
  in its working directory only, so it runs in `web/` as
  `pnpm exec shadcn mcp`: the version is the one locked in `web/` (4.24.1), and Renovate keeps
  it current with the rest. `shadcn mcp init` writes `npx shadcn@latest mcp`
  from the repository root, which would neither be pinned nor find the
  project.
- **shadcn skill** (`skills/shadcn/` of shadcn-ui/ui, MIT): copied verbatim
  into `.claude/skills/shadcn/` with the licence and the upstream commit in
  its `README.md`. Two scoped lint exceptions keep it verbatim: agnix AS-021
  (its body is about 5,400 tokens, the spec recommends under 5,000) and
  rumdl (upstream's Markdown style).
- **`ui-review` skill** (ours): screenshots per role at 375 and 1440 px, in
  English and in Russian or Ukrainian, checked against `DESIGN.md`, then
  `mise run web-e2e` (Playwright + axe) and oxlint `jsx-a11y`.

## Impeccable (trial and adoption, 2026-12-20)

- **The trial.** `PLAN.md` step 1.1 left the choice between Impeccable
  (<https://github.com/pbakaus/impeccable>) and Anthropic's
  `frontend-design` skill to a short trial on one page. Both got the same
  brief (the student's flashcards page) and the same budget, each in its
  own worktree from one commit. The owner compared 11 screenshots per arm
  without knowing which was which and chose Impeccable's design, with two
  changes (the topic's name outside the card; the date a topic was given
  in the list).
- **Quality**, checked on 2026-12-20 (GitHub API, npm): 128.7k stars,
  403k downloads/week, Apache-2.0. One main author with 78 % of the
  commits (4,541 of 5,804); 7 accounts with 10+ commits, two of them bots.
  Very high churn: 14 releases of 4.13.x between 2026-12-09 and
  2026-12-16, `latest` is 4.13.16 and 4.13.17–4.13.19 are `beta`.
  Telemetry is on by default. **Risk:** a single author and fast churn.
  Hence an exact pin (`impeccable` 4.13.16, engine 0.1.51 from its
  per-platform optional packages), bumped by hand after reading its
  changelog, never by a range.
- **The detector is a gate on rendered pages**: inside `mise run web-e2e`
  (`web/e2e/impeccable.ts`), each main page at 375 and 1440 px, logged in
  as its role, is scanned through Chromium's DevTools port
  (`impeccable detect --cdp`), as the trial did. Exit 0 passes, 2 fails
  with `rule: element (what it saw)`, anything else fails as a scan that
  could not run. About 20 s more for the Playwright run on a warm Windows
  PC (25 tests on 8 workers). Proved to fail once: gradient text on the
  flashcards `h1` failed the four flashcards tests with
  `gradient-text: h1… (background-clip: text + gradient)`. Waivers only
  with a reason (`ignores add-value … --reason`); none so far.
- **The source scan is rejected**: on `.tsx` files the detector runs only
  regex rules (its own help: "Non-HTML files: Regex pattern matching"), so
  it cannot see the rendered size, colour or layout a class produces.
- **Telemetry off**: `DO_NOT_TRACK=1` in the mise task and in the call,
  and `"telemetry": false` in `.impeccable/config.json` (the project
  opt-out its source reads; `crates/context/src/telemetry.rs`). A `--cdp`
  scan never uploads (`docs/RUNTIME-ENV.md` upstream: uploads need a
  signed-in local directory scan). Checked once: with the HTTP(S) proxy
  and its API and account URLs pointed at a local listener, a scan made
  no connection. The launcher runs the engine from `node_modules`
  (`IMPECCABLE_NO_ENGINE_CONSOLIDATION`), so nothing goes to
  `~/.impeccable`. pnpm 12 asked for no install permission: neither
  package has an install script. Its Claude Code hooks are not installed.
- **Its skill is not vendored yet.** The plan was to copy the Claude
  build of its skill (`.claude/skills/impeccable/` at the tag
  `skill-v4.13.16`, commit `df119e7`) as agents' design method. That
  folder is 62 files, 2.2 MB: a 570 KB bundled `live-browser.js`, a
  1.1 MB font index, and two 32 KB launchers (`scripts/impeccable`,
  `impeccable.cmd`) that download the engine from GitHub releases into
  `~/.impeccable`. Its `SKILL.md` starts every session with
  `scripts/impeccable context`, which can call `impeccable.style/api`
  (`concept-seed`) when telemetry is on. It cannot be read in full before
  we redistribute it, and neutralising the launchers would mean editing
  it well beyond what agnix requires, so it waits for the owner's
  decision (`PLAN.md` step 1.1).

## Deck file format (step 1.3, 2026-12-20)

- **Format:** plain text, one card per line, the word and the translation
  separated by a tab. Quizlet exports this by default (tab between term and
  definition, new line between rows) and other card apps import it; Anki
  imports it and reads a `#separator:tab` header line. A teacher can bring
  Quizlet sets, and an AI can write such a file.
  <https://help.blooket.com/hc/en-us/articles/16015183359511>,
  <https://help.quizlet.com/hc/en-us/articles/360029977151-Creating-study-sets>,
  <https://intercom.help/knowt/en/articles/10298079-how-to-import-flashcards-from-quizlet-to-knowt>,
  <https://docs.ankiweb.net/importing/text-files.html>
- **The database stays the source.** A file is read into cards and can be
  written from them; a deck is never stored as a file, because answers
  and review states point at card ids.
- **Removing a card** a student has answered hides it from the deck and
  from reviews and keeps its answers (owner, 2026-12-20).
- **No toolbar pinned to the phone's keyboard:** in Safari on iOS 26 fixed
  and sticky elements are misplaced after the keyboard closes
  (`visualViewport.offsetTop` stays stale), and editors still report
  toolbars covered by the keyboard in 2026. The keyboard's own Enter key
  and a "+ Card" button under the last card add a card instead (owner,
  2026-12-20).
  <https://developer.apple.com/forums/thread/800125>,
  <https://bugs.webkit.org/show_bug.cgi?id=297779>,
  <https://lists.w3.org/Archives/Public/public-webapps-github/2026Aug/0162.html>
- **The deck as an editable text file** waits for the admin role (owner,
  2026-12-20).

## Item types (step 2.1, 2026-12-20)

- Every item type of the old format is a Rust enum variant, checked on
  import; an unknown type is refused instead of kept as a placeholder.
  All 179 items of the three exports on hand are of known types (113
  single choice, 39 gap fill, 21 matching, 5 writing, 1 colouring). Key
  word transformation, mark the rows and drawing occur only in the B2–C2
  and reasoning-test files, which are not here yet; they are built from
  the old version's contract (`contracts/content.py`) and tested on
  made-up items.
- What depends on the exam is computed once, on the server, when an item
  is read: a key word transformation's word limits from the level (B2
  2–5, C1 3–6, C2 3–8, Cambridge handbooks) and its sentence split at the
  gap. The page never repeats the rule (the old version had the gap
  pattern in Python and JavaScript).
- A lesson takes no answer to items a person marks (writing, colouring,
  drawing): it would record an answer event as wrong that nobody checked
  (owner, 2026-12-20). They are shown with a note; the exam runner (step
  3.2) takes them.
- Option shuffle is read and shown in the preview, but a lesson keeps the
  printed order, so a class discusses the same letters. Shuffling per
  student comes with the exam runner.
- A colour of a colouring task reaches the page's styles, so the importer
  accepts only a CSS colour name or `#` with 3 or 6 hex digits.
- Answers stay strings: the text for writing and a key word
  transformation, `1` or `0` for a row, `{"w", "h", "strokes"}` for a
  drawing in the old version's format (its grader reads it).
- A colouring is saved as strokes with their colour,
  `{"w", "h", "strokes": [{"colour", "points"}]}`, not as the old
  version's PNG data URL: a few KB instead of 0.5–1.2 M characters (the
  old server needed a 4 MB answer limit for it), and the teacher sees the
  same strokes over the picture. Old answers are not carried over, so no
  compatibility is needed (owner, 2026-12-20).

## Drawing on a picture (step 2.1b, 2026-12-20)

- Colouring and drawing open a full-screen window; the page shows the
  picture with what is drawn as a button. The old version first drew on
  the page and then moved to a window, because a finger on the picture
  could not scroll the page on a phone (its CHANGELOG) (owner,
  2026-12-20).
- Pointer events, no library (owner, 2026-12-20): one pointer at a time,
  coalesced events where the browser has them, `touch-action: none` only
  inside the window. Strokes are SVG paths rather than a `<canvas>`: React
  redraws them, they stay sharp at any size, and the teacher's view of an
  answer will reuse them.
- Strokes are in the picture's pixels and kept under the old grader's
  caps (250 strokes, 4 000 points, 200 000 characters; the grader allows
  300, 5 000 and 300 000): points closer than 1/300 of the width are
  skipped, and the answer is simplified (Ramer–Douglas–Peucker) until it
  fits, as the old version did.
- The picture is multiplied over the strokes (`mix-blend-mode: multiply`),
  so colour shows through the white of a line drawing whether its
  background is white or transparent, and its lines stay on top.

## Exam bank (step 2.3, 2026-12-20)

- Split in two PRs (owner, 2026-12-20): 2.3a is the bank itself (year,
  papers and minutes, search, filters and sort, unpublish, a guarded
  delete); 2.3b imports and exports an exam through the browser.
- The paper of a section follows from the level and the section's skill,
  as in the old version (`contracts/papers.py` there), never stored per
  section. The minutes of each paper are stored; an import takes the
  file's `paper_minutes`, else its `duration_minutes` split by the
  official Cambridge times, else the official times. The old exports
  carry a total that is not always the official one (B1 2022: 90 minutes
  against 126), so the split can be short; the teacher corrects it in the
  preview.
- Minutes may change on a published exam too: they are how the exam is
  run, not content a teacher approves (owner, 2026-12-20).
- The year is a column, filled at import from the file, the title or the
  id (the old version read it from the title each time); the editor of
  step 2.4 corrects it.
- Delete has no "delete anyway": an exam a student answered is refused,
  and the teacher unpublishes it instead. Answers are events that
  analytics and history are built on (domain rule 3); the old version's
  forced delete wiped them (owner, 2026-12-20). The foreign key from
  `answer_events` stays without a cascade, so an answer saved during the
  delete makes it fail rather than vanish. Unpublish and delete are both
  refused while a lesson room on the exam is open.
- The filters live in the page address and run in the browser: a school
  has tens of exams, and the address keeps the list when the teacher comes
  back from a preview.
- For 2.3b (owner, 2026-12-20): export is a `.zip` of `<id>.json` and its
  `assets/` folder, the layout `server import-exam` reads; import takes
  the JSON and the chosen files, not a zip, so the old exports load as
  they are and the server never unpacks an archive (zip bombs, paths
  leaving the folder).
- 2.3b libraries (quality checked 2026-12-20, GitHub and crates.io data):
  - axum's `multipart` feature, built on `multer` (MIT; 45 M downloads in
    90 days, pushed 2026-11-24, 4.0.0-rc.1 out). Taken with a named risk:
    only 2 people have 10+ commits; it is axum's own extractor, so a
    replacement would come from axum's maintainers.
  - `zip` (zip-rs/zip2; MIT; 134 M downloads in 90 days, 19 people with
    10+ commits, weekly releases). Taken with `default-features = false`:
    no bzip2, zstd, lzma or AES in the tree; pictures and recordings are
    compressed already, so the archive stores them as they are. Risk:
    frequent major versions (9.x), so the version is pinned.
    `ZipWriter::new_stream` writes without seeking, so the export streams
    from a blocking thread through a bounded channel.
  - `async_zip` refused: 0.0.x, about one release a year, its maintainer
    calls spec compliance too much for one person, and uv keeps a fork.
    A zip writer of our own was not needed.
  - `tempfile` (MIT/Apache-2.0; 326 M downloads in 90 days): the folder of
    an upload's files is removed whatever the outcome.
- Import limits: 50 MB per file (the old version's) and 300 MB per request
  (the old exports take 70 MB with every level's files), checked in the
  browser first. The upload's files go to a temporary folder inside the
  assets directory, on the disk the copies go to.
- Import of a known source id is refused (409), with no "replace" or "new
  id" as in the old version: the teacher deletes the exam first, and an
  exam students answered stays (owner, 2026-12-20).
- A refusal shows a translated sentence plus the server's reason in
  English ("asset x.png: the file was not chosen"): a detail for whoever
  prepared the file. No progress bar: on the teacher's PC the upload goes
  to localhost and takes seconds (owner, 2026-12-20).
- A browser sends a chosen folder's files with their path inside it; the
  server matches by the last part of the name.

## Content versions (step 2.4, 2026-12-21)

- Split in two PRs (owner, 2026-12-21): 2.4a the versions and the editing
  API; 2.4b the editor page with its forms, autosave and uploads.
- Versions as Moodle 4 keeps questions: an entry with many versions, and
  an attempt stays on the version it was started on
  (<https://stack-demo.maths.ed.ac.uk/demo/question/upgrade.txt>,
  <https://elon.teamdynamix.com/TDClient/1947/ITSelfServicePortal/KB/Article/148347/Question-Versioning>).
  The exam keeps its source id, files and minutes; a version
  (`exam_versions`) has the title, level, year, sections and items.
- A version is a draft (edited, at most one), published (at most one) or
  retired. A published version is never changed: editing a published
  exam copies it into a new draft with new section and item ids, so an
  answer keeps pointing to the item the student saw, and analytics read
  the old key. This replaces the old version's "typo fix" on published
  content with `force`, which changed keys under finished answers
  (its CHANGELOG 609–622).
- Publishing a draft retires the published version; unpublishing retires
  it too. Publishing an exam with no draft and nothing published puts its
  newest version back: it was approved once and has not changed.
- The preview, the editor, the bank and the export show the current
  version (the draft when there is one); a lesson room runs the published
  one, so a draft edited during a lesson changes nothing in the room.
- A draft is saved as it is, half-finished included (owner, 2026-12-21):
  only the shape is checked on save. A broken key, a missing file or an
  exam without sections is listed with the exam (`problems`, with the
  section and item) and publishing is refused (`422`) until it is fixed.
  The old version refused the save instead, which loses typing under
  autosave.
- A saved item or stimulus keeps the fields the server does not know yet
  (spelling rules, replay limits) while its kind stays the same.
- Items keep the order of their stimulus: only a section of standalone
  questions (an empty passage) reorders them, the old version's rule 7.
- Copy as a draft makes a new exam (`<id>-copy`, `-copy-2`, …, title
  "(copy)") with its own copies of the files.
- Files belong to the exam, not to a version; the editor of 2.4b adds a
  new file under a new name rather than replacing one a published
  version shows (owner, 2026-12-21: uploads in 2.4b).
- Two teachers on one draft: the last save of each field wins; no
  conflict detection for now (owner, 2026-12-21).
- The minutes stay per exam (how it is run, not content); a paper a
  draft adds without stored minutes gets the official ones.
- 2.4b is split again (owner, 2026-12-21): 2.4b the editor page with the
  single choice, gap fill and matching questions; 2.4c the other item
  types and "Copy as a draft" in the bank.
- Autosave per block (the title, a section, a question): a block is sent a
  second after the typing stops and at once when focus leaves it, one save
  at a time, and says where it stands in words with an icon ("Saving…",
  "Saved", "Not saved" with "Retry"). A silent autosave cannot be told
  from no saving, and a failure must be loud
  (<https://www.saasui.design/blog/saas-autosave-save-states-ux-patterns>,
  <https://blog.codeminer42.com/auto-saving-forms-done-right-1-2/>).
  Another section opens only once the open one is saved.
- Leaving the editor first sends what is not saved yet; only a change the
  server did not take asks "Leave the editor?". Closing or reloading the
  tab with such a change gets the browser's own question. TanStack
  Router's `useBlocker` with `shouldBlockFn`, `enableBeforeUnload` and
  `withResolver`
  (<https://tanstack.com/router/latest/docs/framework/react/guide/navigation-blocking>).
- Opening the editor of a published exam changes nothing: "Edit as a new
  draft" starts the draft, so looking never makes a version.
- A draft of a published exam may be discarded after a question
  (`DELETE /api/exams/{id}/draft`, owner 2026-12-21); a draft that is the
  exam's only version is refused, the teacher deletes the exam instead.
- Publishing waits until nothing is left to fix and every block is saved.
- New files are uploaded one at a time from the field that uses them
  (`POST /api/exams/{id}/assets`); a name in use gets a number
  (`sign-2.png`), so a file a published version shows is never replaced.
  A field chooses from the exam's files of its kind (picture or
  recording) instead of a typed name.
- Keys are chosen, not typed: the correct option from the letters, a
  matching key from the pool's letters. An option keeps its letter when
  another is removed, and a new one gets the letter after the last, so
  the keys items name never move.
- Sections and questions move with "up" and "down" buttons (keyboard
  first, no dragging); a question moves only where the section leaves its
  order free (`Section.fixed_order` from the server).
- The drawing item's key (zones, lines) stays read-only in the editor and
  is changed through export and import; a tool to draw it on the picture
  is an idea in `IDEAS.md` (owner, 2026-12-21).
- What the student sees of the chosen section stands beside the form from
  1536 px and under it below that; it shows the saved content.
- 2.4c (owner, 2026-12-21): a drawing's picture is read-only too, beside
  its key: the key's zones lie on the picture, so another picture would
  move them. A new drawing is not offered, since it cannot be made
  without a key.
- A row to mark has no marks field: it always earns one (the server's
  `points()`). A question's marks stop at 20, the server's check.
- A blank entry of a list of accepted answers accepts nothing, in marking
  and in the check before publishing: the editor's "Add" buttons leave
  empty fields, and an empty variant of a key word transformation's half
  used to make the other half alone a right answer.
- "Copy as a draft" asks nothing first (docs/DESIGN.md asks only before a
  step that cannot be undone or affects others): the copy opens in the
  editor; a refusal shows in a small window, since the menu is closed by
  then.

## Students and groups (step 3.1, 2026-12-21)

- The old version had no accounts or groups: a test held its own roster
  of typed names, each with a 4-character PIN printed on a card; a student
  picked their name from a public list and typed the PIN. Five wrong PINs
  locked the name for 5 minutes, so anyone with the link could lock a
  classmate out (its `docs/OPERATIONS.md` 178–187), and an earlier lock
  per address shut a whole class out behind the school's one address (its
  CHANGELOG 599–605).
- Students join with their accounts only (owner, 2026-12-21): an assigned
  exam appears in the student's "My tests", so a join code would add
  nothing. Since step 5.1i the student may set the account's password
  themselves, picking their name from a test's link ("Picking one's name"
  below). The QR the teacher shows (3.1c) holds the address of the login
  page. A new student, for a placement test too, gets an account from the
  teacher in seconds.
- A teacher creates student accounts in the Students section and gives the
  password; a new password ends the student's sessions (the password hash
  is the session's auth hash). `server create-user` still makes teachers.
- Groups belong to the school, like exams (owner, 2026-12-21): any teacher
  sees and changes every group. A group has a name (unique regardless of
  case), a Cambridge level (not the reasoning test) and its students; a
  student may be in several groups; deleting a group keeps its students.
- A light limit on guessing passwords (owner: a light one, nobody will
  try hard): after 10 failed logins in a row a username waits a minute
  from its last failure (`429` with `Retry-After`); a login clears the
  count, failures older than 15 minutes are forgotten, and a teacher
  lets a student in at once ("Let in now", or a new password). The count
  is per username, never per address (OWASP: tie it to the account, and
  mind that a lock lets others lock an account out:
  <https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html>;
  NIST SP 800-63B-4 requires a limit on failed attempts:
  <https://pages.nist.gov/800-63-4/sp800-63b/authenticators>). It is kept
  in memory, so a restart forgets it, and unknown usernames count too, so
  a `429` does not tell which accounts exist. A classmate typing wrong
  passwords on purpose delays a login by a minute at most.
- Libraries for 3.1c, checked on 2026-12-21 (crates.io, GitHub API):
  - `qrcode` 0.15.0 (2026-11-19, MIT/Apache-2.0), 12.1M downloads/90
    days, 567 stars; draws SVG itself, its one dependency (`image`) is
    optional. Risk: one main author (139 of about 180 commits).
  - `if-addrs` 0.16.0 (2026-12-07, MIT/BSD-3-Clause), 13.6M downloads/90
    days, depends only on `libc` / `windows-sys`; lists every address of
    the PC, so the teacher picks the classroom one when a VPN or a virtual
    adapter adds others.
  - Windows Defender Firewall blocks unsolicited inbound connections; the
    first time the exe listens on the network Windows asks, and the
    teacher allows "Private networks". A refusal is undone in "Allow an
    app through Windows Firewall"
    (<https://support.microsoft.com/en-us/topic/654559af-3f54-3dcf-349f-71ccd90bcc5c>,
    <https://support.arduino.cc/hc/en-us/articles/4506515275548>).
- Logging in while another account is logged in keeps the session id:
  `axum-login` 0.19 cycles the id only when the session had no user
  (`session.rs`, `login`). The end-to-end tests met it when a student
  logged in inside a context that still held the teacher's cookie.

## Tests (step 3.1b, 2026-12-21)

- An exam is the template in the bank ("A2 Key 2016"); a test is one
  sitting of it: a title ("A2 Key for group 1"), the exam, the papers, the
  minutes, an open and a close time and the students (owner, 2026-12-21).
  One exam may have many tests: the same tasks for group 1 on Tuesday and
  group 2 on Thursday. The interface says "test", the code "assignment"
  (`assignments`, `exam_attempts`), so it is not taken for the tests of
  the code.
- A test is given to students, not to groups (owner): the teacher finds
  them by level, then group, then picks; the test keeps the students
  chosen. A student who joins a group later does not get its earlier
  tests. Moodle and Canvas give dates to groups with overrides per student
  (Moodle: a user's override wins over a group's; among groups the most
  lenient wins:
  <https://docs.moodle.org/405/en/Quiz_settings>; Canvas: a student's dates
  over a section's: <https://community.canvaslms.com/docs/DOC-2971>,
  <https://kb.uwstout.edu/95087>); the owner chose the simpler model: a
  student with other conditions (only Listening, another day) gets a test
  of their own.
- Minutes: the exam's minutes of the chosen papers (the Cambridge times
  unless changed in the bank) unless the teacher sets the whole test's;
  a test that keeps them follows later changes in the bank. Each student
  may get extra minutes on top (owner). How they act on a running or
  finished attempt is step 3.2 (`docs/PLAN.md`).
- A test is sat on the exam's published version: only a published exam
  is chosen, and joining makes the attempt on the version published then,
  which it keeps. An exam a test uses is not deleted; unpublishing it
  hides the test from students who did not start and refuses starting.
- Once a student started, the exam, the papers and that student stay and
  the test is not deleted; the title, minutes, window, other students and
  extra minutes still change. The database's foreign keys refuse the rest,
  so a change made while a student joins cannot slip past the check.
- "Start" asks first ("Your time starts now: 35 min"): the attempt's
  start is the timer's start in step 3.2, and it cannot be undone.
- The window is chosen with the browser's `datetime-local` field: Baseline
  widely available since October 2021, within the browsers we support
  (<https://developer.mozilla.org/en-US/docs/Web/HTML/Element/input/datetime-local>,
  <https://caniuse.com/input-datetime>). Like the file control, its words
  and format follow the browser's language, not the app's. Times cross
  the API as RFC 3339 in UTC; the page shows them in the browser's time
  zone.
- The form of a test is a page (`/teacher/tests/new`,
  `/teacher/tests/$testId`), not a dialog: an exam, papers, minutes, two
  times, filters, a list of students and extra minutes are too much for a
  window. The exam's "Students" tab of `docs/DESIGN.md` is dropped: tests
  have their own section.

### On-site tests (step 5.1a, 2026-12-24)

- Two kinds of test (owner, 2026-12-24). **In a window** is the test
  above: open for a span, such as a whole day; each student starts when
  they like and gets the full minutes, the official ones by default.
  **On site** is sat by everyone at once: it has a start time, and every
  attempt's time runs from it, not from the student's "Start". A student
  who comes late has less time, as in a real exam; the teacher gives
  minutes with "Give time". It is also the lesson's mock exam (step 5.1).
- An on-site test has no window (`opens_at`, `closes_at` NULL; a check
  ties them to the kind). Its start may be left empty: it then waits for
  the teacher's "Start now" (`POST /api/assignments/{id}/start`), which
  also moves a planned start earlier, so a teacher in the classroom starts
  when everyone is in. The start is kept to the second, as the API gives
  it back and the form sends it.
- The attempt keeps `started_at` = the test's start, so the timer of
  step 3.2 (`attempts::time::time_at`) works unchanged; the close time
  that cuts a window test's minutes is absent (`i64::MAX`).
- Joining waits for the start (`409`) and is refused once the student's
  minutes from the start are over (`409`): such a test leaves "My tests",
  as a closed window test does. A late student takes the minutes of the
  test's first attempt, so a change of the exam's minutes in the bank
  during the test cannot give them another end.
- Once a student joined, the kind of any test stays, and an on-site test
  also keeps its start and minutes (`409`), so everyone ends together.
  Before that, both change freely.

### The live screen of a mock exam (step 5.1b, 2026-12-24)

- A mock exam's room runs an on-site test: the answers live in the
  attempts, so the timer, saving, grading and results are those of a test,
  and a server restart loses only the room. The room keeps what is live
  only: the pace and the part the teacher shows. Its exam has the sections
  of the test's papers only, so `go_to` indexes the parts sat.
- A test has one room at most (`Rooms::open` gives the open one), so
  "which part may students answer" has one answer.
- The teacher's progress is read from the database on a change, not kept
  in the room: the attempt routes already write it, and a room that does
  not hold it cannot drift from it. The attempt routes only announce
  "changed" on the room's channel; the teacher's connection reads at most
  twice a second (a class of 15 typing would otherwise read on every
  keystroke's save) and again 200 ms after the earliest deadline, since a
  time running out writes nothing anyone could announce. Students'
  connections never read it.
- Teacher-paced refuses an answer outside the part shown with `423
  Locked`, not `409`: the runner already reads `409` as "the time
  stopped" and would end the test on the student's screen. Only answers
  are refused; the part on screen is the client's to follow.
- "Stop the exam" hands every running attempt in through the same ledger
  and grading as a student's submit, and closes the test (step 5.1h).

### Listening on site (step 5.1c, 2026-12-24)

- One speaker at the teacher (owner, 2026-12-24): everyone hears the
  recording at the same moment, with the timings of a real exam. The
  room of the test keeps the tracks and their progress in memory and
  applies the teacher's player reports through the same pure rules as a
  student's player (`attempts::listening::apply`): in order, a locked
  recording at most its plays, no pause. One copy for the test, not one
  per attempt: nobody but the teacher plays.
- Kept in the room, not in `attempt_tracks`: a restart ends the room, and
  with it the speaker; the teacher starts the next recording by the
  rules again. Writing them per attempt would make 15 copies of one fact.
- A student's own track report on site is `409`, and the attempt's view
  gives no tracks, so an old or edited runner cannot play a second copy
  over the speaker. The room's shared `play`/`pause`/`seek` (the
  discussion lesson's player) are refused in a mock exam, so only the
  exam's rules move a recording there.

### On-site tests in Tests (step 5.1d, 2026-12-24)

- The test form asks "How students sit it": in a window or on site. On
  site it shows one "Starts" field instead of the window; left empty, the
  test waits for "Start now" in the tests' menu, which asks first ("A
  student who joins later has less time"). The menu offers it only while
  the test has not started, read when the menu opens.
- The form keeps the start as saved, to the second, and sends it back as
  it is while the field still shows it: "Start now" is not on a whole
  minute, and a start cut to the minute would look moved to the server
  (`409` once a student joined).
- Once a student joined, the kind is locked in the form, and on site the
  start and the minutes too, as the server keeps them.
- "My tests" says when everyone starts, or that the teacher starts the
  test, with no "Start" before it. While an on-site test waits, the list
  is read every 5 s instead of 30 s, so the class sees "Start" within
  seconds of the teacher's start. Starting says when the student's time
  ends (the start plus their minutes), since it does not start now.

### The teacher's side of a mock exam lesson (step 5.1e, 2026-12-24)

- The lesson form asks "How the lesson runs": together (as before) or a
  mock exam. A mock exam takes the papers (all by default), the minutes
  (the exam's unless typed) and "You lead the parts" (student-paced by
  default); the test waits for "Start now" in the lesson.
- The teacher of a room on a test gets a screen of its own, monitoring
  first: when the test starts or started, "Start now" and "Stop the exam"
  (both ask first), "End the lesson", then a row per student (online, the
  time, the part on screen, questions answered of all and per part, "Give
  time"), then the pace switch and the part shown.
- The time in a row counts down on the page from the room's last snapshot,
  as the student's timer does from its last answer; the device's clock is
  read only to tell a planned start from a past one.
- The teacher's Listening player is the runner's (`ListeningPlayer`), with
  its reports sent to the room (`track`) instead of over HTTP; the room's
  snapshots bring the tracks back. One speaker, the rules of 3.2c.
- The start time comes from the tests' list (`GET /api/assignments`): the
  room's snapshot does not carry it, and it changes only by "Start now",
  which reads the list again.

### The student's side of a mock exam lesson (step 5.1f, 2026-12-24)

- A student in a mock exam room sees "The test has not started yet" and
  tries to join on each snapshot of the room; the teacher's "Start now"
  sends one, so the test opens within a moment. Then the student's own
  test runs inside the lesson: the same runner as `/tests/{id}`.
- Teacher-led, the runner goes to the part the teacher shows and locks the
  answers in any other part (the student may still read them). A save the
  server locks (`423`, the teacher moved on while the student typed) is
  kept and tried again like a network error, so it saves once the part is
  shown again or the pace changes; it is not taken for the end of the time.
- On site the attempt says so (`on_site` in `GET /api/my/attempts/{id}`):
  a part's recording becomes the line "The recording plays from your
  teacher's speaker", with no player, also outside a lesson; while one
  plays, the lesson shows which.

### Checking a mock exam together (step 5.1g, 2026-12-24)

- The teacher shows a part's answers only once every attempt is finished
  (handed in, out of time or stopped, no minutes waiting); the server
  checks it before taking the `check`. Students who never joined do not
  hold it back, and after the first check nobody joins: the keys are out.
- Nothing new is recorded: the answers are the attempts', already graded
  in the test's results (3.3). The room only marks the parts shown.
- A student's lesson exam of a mock exam carries no items of a part not
  yet shown, so its keys never reach the student's browser before then.
  (Before this step, `GET /api/lessons/{id}/exam` gave a mock exam's
  student the whole keyed exam during the test.) A lesson answering
  together still sends the keyed exam: nothing is at stake there.
- The teacher sees, under each question, every answer and how many got
  it right (names: step 5.1h); a student sees their own answers and the
  right ones, on the part the teacher shows.

### The gaps of 5.1 (step 5.1h, 2026-12-24)

The autonomous run of 5.1 left these open; the owner decided them after
reviewing #47–#53.

- **"Stop the exam" closes the test** (owner). In a lesson Stop means
  "everyone stops, we check now"; a latecomer who could still join would
  hold the check back or see the keys. So `assignments.stopped_at` is
  set first, then the running attempts are handed in: a join still
  running holds the test's row (`FOR SHARE`), so it ends before the close
  and its attempt is handed in with the rest. A join after it is `409`,
  and the test leaves "My tests" of a student who never joined. A test
  that has not started cannot be stopped (`409`): the teacher deletes or
  edits it instead.
- **A stopped test reaches the student at once.** The room's snapshots
  carry `stopped`; the student's runner reads its attempt again when it
  turns true, so the test ends on the screen, and a student who never
  joined reads "Your teacher has stopped the test". A student sitting the
  test outside a lesson has no live connection and still learns it at the
  next save or when the time ends; "Give time" after a stop also reaches
  the student only at the next read.
- **No names while checking together, until the teacher turns them on**
  (owner): the teacher's screen may be on the projector. Without names
  each answer shows once with how many gave it, most given first, so the
  order of the list does not point at anyone. The switch lives on the
  teacher's page only: the server still sends the names to the teacher.
- **"Give time" is refused while a mock exam is checked together** (`409`,
  and the button goes): the minutes would reopen an attempt while the
  right answers are on every screen.
- **"Open the lesson"** sits in an on-site test's menu in Tests, for a
  test whose exam is published: it opens the test's room, or the one
  open, and goes to the live screen.
- **The lesson form picks students as the test form does**
  (`StudentPicker`: level, then group, then students).
- **The pace a mock exam starts with** stays student-paced (owner): as
  in a real exam, the teacher switches when they want to lead.

### Picking one's name (step 5.1i, 2026-12-24)

- For the tests of 2026-12-25 the owner wants the old version's flow back
  in part: a list of names, a student clicks theirs and goes on. Unlike
  the old printed PIN, the student makes up the password on the first
  click, which takes the name; "In progress" shows on it from then on, and
  the name logs in only with that password, also to come back after a
  closed page (owner, 2026-12-24).
- The list is a test's own link (owner: a link per test, not one list of
  the school); it was `/pick/<test id>` until "Test links" below replaced
  it: it shows that test's students only, while
  the window of a test in a window is open; before and after, and for an
  on-site test, it answers `404`. A student not on the test is never taken
  through it, nor a teacher's account.
- An account without a password is a student's only (a check in the
  table), and no password logs it in; the dummy hash keeps the timing of
  an unknown name. Taking a name is one `UPDATE … WHERE password_hash IS
  NULL`, so of two students picking it at once one gets `409`.
- Anyone with the link can take a classmate's name before them (the old
  version's lock problem in another form). The owner chose the teacher's
  "Free the name" in Students: the password goes, the session of whoever
  took it ends (the hash is the session's auth hash), the name is free on
  the link again, and the answers given under it stay for the teacher to
  look at.
- The password keeps the rule of every account: at least 8 characters
  (NIST SP 800-63B), typed twice; the wait after 10 wrong passwords in a
  row applies as to any login.
- The link's dialog shows the address in a field to copy by hand, and a
  "Copy" button only on a secure page: the clipboard API needs one, and
  the classroom address is plain HTTP
  (<https://developer.mozilla.org/en-US/docs/Web/API/Clipboard_API>).

### Test links (2026-12-25)

- `/pick/<test id>` had sequential ids: anyone could open another group's
  list (`/pick/12`) and take a stranger's name, and the owner found it
  ugly. It is gone (replaced, not kept beside the new one).
- The owner chose a link that reads well and cannot be guessed:
  `/winter-2026/a2-0900-green-apple`. The first part is the season of the
  test's window when the link is made (December to February are the
  winter of the December's year, so December 2026 to February 2027 is
  `winter-2026`; March to May spring, June to August summer, September to
  November autumn; taken in UTC). Then the teacher's readable name
  (lowercase latin letters and digits joined by dashes, at most 30, such
  as `a2-0900` or `b2-1`; the exam's level when none is given), then two
  different English words drawn by the server. The words are the secret.
- The words come from our own list (`crates/server/src/assignments/
  words.txt`, 1,250 words, not a licensed list): simple words a child
  knows, 3 to 7 letters, nothing rude, sad or scary, no word that sounds
  like a rude one or like another on the list, no season names. They are
  drawn with the operating system's random numbers (`getrandom`, already
  in the tree), without bias. That is 1,250 × 1,249 ≈ 1.56 million links
  per name.
- A readable link without a secret (`winter-2026/a2-0900`) would be as
  easy to guess as `/pick/12`, hence the words. Guessing is also
  limited: after 20 lookups of links that do not exist within an hour
  (a sliding window, in memory), a client address gets `429` with
  `Retry-After` (RFC 6585, <https://www.rfc-editor.org/rfc/rfc6585#section-4>)
  on every link until the oldest of those misses is an hour old. A link
  that exists is refused too: otherwise a guesser past the limit would
  still learn which guesses hit. At 20 a hour, half the pairs of one name
  take one address about 4 years. Only unknown links count, so a student
  reloading a link that is not open yet is never shut out; an unknown
  link and a closed one answer the same `404`.
- The client address is the socket's peer. Behind the exam server's Caddy
  every peer is loopback, so then the right-most `X-Forwarded-For` address
  (the one the proxy saw) counts; the header is never trusted from
  another peer, since anyone can write it
  (<https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/X-Forwarded-For#security_and_privacy_concerns>).
  On the teacher's PC students reach the server directly over the LAN.
- The link is stored with the test (unique) and stays when the window
  moves, so a link already sent keeps working. The teacher sets the name
  in the test's form (a new name is a new link) and draws new words with
  "New link" in the link's dialog; the old link then stops working. An
  on-site test has no link. Tests saved before links got one, named by
  their level, when the server starts.
- The owner asked what is logged: every successful login (user, role,
  client address, User-Agent) and every name taken on a link (test,
  student, address, User-Agent) at `info`; every unknown link and every
  refusal of the limit (address, the link asked) at `warn`. Never a
  password.

### Exam day on a rented server (2026-12-24)

- The owner: the tests of 2026-12-25 run on a rented server for about 100
  students at once, at most $10, taken down on 2026-12-26 after the
  database is copied to the PC.
- Researched on 2026-12-24:
  - DigitalOcean: a 2 vCPU / 4 GB droplet costs $0.03571 an hour, billed
    by the second since 2026-01-01, about $1.75 for 48 hours; new
    accounts get $200 of credit for 60 days. The card gets a hold; some
    accounts are asked for a $5 PayPal payment
    (<https://www.digitalocean.com/pricing/droplets>,
    <https://try.digitalocean.com/freetrialoffer>).
  - Hetzner is cheaper (CX23 €5.99 a month, billed hourly), but a new
    account may wait for an ID check "usually within a business day", and
    2026-12-24 to 26 are holidays in Germany
    (<https://docs.hetzner.com/general/security-and-identify/fraud-prevention-faq/>).
    Vultr (about $0.030 an hour) is the fallback
    (<https://www.vultr.com/pricing/>).
  - HTTPS without a domain: sslip.io and nip.io are not on the Public
    Suffix List, so all their users share Let's Encrypt's 50 certificates
    per domain per week (<https://letsencrypt.org/docs/rate-limits/>);
    the certificate is taken the day before. Let's Encrypt also issues
    6-day certificates for an IP address since 2026-01-15
    (<https://letsencrypt.org/2026/01/15/6day-and-ip-general-availability>).
    A Cloudflare quick tunnel caps 200 requests in flight and has no SLA
    (<https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/trycloudflare/>):
    the last resort only.
  - Load: 100 students saving every few seconds are 20–50 requests a
    second; Axum and Postgres handle thousands on one core
    (<https://blog.vonng.com/en/pg/pg-performence/>), so 2 vCPU leave a
    wide margin. A load test on the droplet confirms it the day before.
- The exams on that server are the school's private content on a rented
  machine for two days; the owner accepted it for the exam day. The
  steps are in `PLAN.md`, "Exam day, 2026-12-25".

## Classroom network (step 3.1c, 2026-12-21)

- The server listens on `127.0.0.1` only unless `SERVER_ADDR` says
  otherwise. A teacher opens the app to the classroom network without a
  restart; it starts closed on every run (owner, 2026-12-21: nothing is
  open to a network at home, and opening it is one click), so no setting
  is stored. The switch sits at the foot of the teacher's sidebar, with
  its state in words on every page (owner).
- Opening binds each IPv4 address of the PC on the server's port, not
  `0.0.0.0`. Windows lets a socket on `0.0.0.0:X` and one on
  `127.0.0.1:X` live side by side (the specific one wins for its address:
  <https://learn.microsoft.com/en-us/archive/blogs/wndp/changes-in-socket-bind>,
  <https://learn.microsoft.com/en-us/windows/win32/winsock/using-so-reuseaddr-and-so-exclusiveaddruse>),
  but Linux refuses the second bind, and the always-on server of later
  steps may run Linux. Closing stops the listeners: no new connections;
  those already open (a live lesson's WebSocket) end on their own.
- The QR code holds the login page at the chosen address
  (`http://<ip>:<port>/login`); the server draws it as SVG (`qrcode`, no
  `image` dependency) only for an address it is open on, so the endpoint
  cannot be used to draw arbitrary text. Every address is listed with its
  adapter's name, since a VPN or a virtual adapter adds addresses the
  phones cannot reach.
- Windows Firewall (<https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules>):
  the first time an app listens on the network, Windows asks; an
  administrator's "Allow access" makes allow rules, while a refusal, a
  closed prompt or any answer from an account that is not an
  administrator makes block rules, and a block rule wins over an allow
  rule. Hence the note in the window: allow it with an administrator's
  account; if blocked, an administrator allows English School in "Allow an
  app or feature through Windows Defender Firewall". The rule is per exe
  path, so a moved exe asks again.
- The server's tests list `127.0.0.2` (a loopback address) as the PC's
  address, so a real listener opens without a firewall prompt; the
  end-to-end tests fake `/api/network`, since opening the shared test
  server would bind the developer's real addresses.

## Exam runner (step 3.2, 2026-12-21)

- The screen copies Cambridge's digital exam (candidates' FAQ, January
  2025: <https://www.cambridgeenglish.org/Images/696254-faqs-digital-cambridge-english-qualifications.pdf>):
  a timer at the top in whole minutes, minutes and seconds in the last 5,
  red in the last one, and it can be hidden; answers change at any time
  before the end; an unanswered question is marked in the navigator;
  highlighting in Reading; a live word count in Writing; volume in
  Listening, no pause, each track twice. Young Learners (Pre A1 Starters,
  A1 Movers digital FAQ, 2024): twice too, Task 4 as often as wanted
  (<https://www.cambridgeenglish.org/Images/722414-cambridge-english-qualifications-for-young-learners-faqs.pdf>).
- One timer for the whole test (owner). The time is a ledger, not a
  stored deadline: at the start the attempt keeps the test's minutes then
  (the bank's when the test has none) and the student's extra minutes
  then; `attempt_time_events` adds the teacher's grants, the student's
  "Start" after a stop, and the submit, each at the server's clock with
  the attempt row locked. One pure function reads the ledger and the
  current time: the first run ends at the earlier of start + the test's
  minutes and the close time, plus the extra minutes; a grant during a run
  moves its end; after a stop (time up or a submit) grants wait, and
  "Start" runs them from then. Minutes left at a submit are not given
  back. Changes of the test's minutes reach only students who have not
  started.
- The close time cuts only the test's own minutes; extra minutes and
  minutes given later run in full, past it (owner, 2026-12-21: otherwise
  an attempt cannot be reopened after the window). The old version did the
  same: a reopen with minutes overrode the window's hard close.
- The teacher gives time with "Give time" on the student's row of the
  test (owner); the form's extra minutes change only before the student
  starts (`409` after), so a figure fixed in a form never reopens a test
  without a word.
- The client gets the time left in milliseconds with each answer, not
  only a deadline, so a phone with a wrong clock counts right (the old
  runner counted from the device's clock). Saves are taken while the
  attempt runs and up to 10 s after its time ran out (requests on the
  way); never after a submit.
- An answer is stored per item with the client's revision number; an
  older revision arriving late (a retry) is ignored. Domain rule 3's
  events (correct or not, response time) are written by grading in step
  3.3, when correctness is known; `answer_events.correct` is required.
  The response time comes from the first time the part was shown, which
  the runner reports with the part on screen (also where a reload
  resumes).
- The student's exam has no keys, rubrics or marking notes (owner,
  2026-12-21): the domain rule below dropping the old "keys never reach
  the client" stays for the lesson room, where the check reveals them.
  Single-choice options with `shuffle_options` come in an order of the
  attempt's own, the same after a reload. Their letters follow the order
  shown (A, B, C from the top), not the option's key, which a shuffle
  would show as "A, C, B" (owner, 2026-12-24); the answer saved is still
  the key. Only a student's test letters by place: the preview, a lesson
  (printed order), checking together ("B × 3") and the teacher's view of a
  work show each option's key, the letter the class and the teacher name.
- Attempts made before step 3.2 have no stored minutes: they count as
  over, and the teacher gives time.
- The runner screen (step 3.2b, owner 2026-12-21): "Review later" flags
  and highlights are kept in the student's browser only, a personal note
  lost on another device. Highlights cover a part's text (the passage),
  not the questions, whose fields change the text around them; without
  the CSS Custom Highlight API no tools show.
- Typed answers are sent a second after the typing stops and on leaving
  the field, so a time-up loses at most a second of typing; the lesson
  room keeps sending on Enter or blur only. A failed save is retried
  after 1, 2, 4 … 30 s; handing in waits until everything is saved and
  says so when it cannot.
- "Continue the test" in "My tests" joins again: the join gives the
  attempt made before, so the list needs no attempt id.
- Listening (step 3.2c) is a server state machine, the old version's
  rules kept (its `delivery/audio.py`, and the five reworks in its
  changelog): the Listening paper's parts are grouped into tracks (a part
  with another recording starts one; the same recording or none continues
  it); tracks play strictly in order, as in Cambridge, while the other
  papers' parts stay free (owner); a track opens once the one before
  ended or was skipped, and its start closes the ones before. The server
  keeps per attempt and track the plays started, where the player stands
  and how far it got (reported every 5 s), so a reload neither resets a
  play limit nor loses the place: a play cut by a reload or by the browser
  goes on where it stopped without spending a play; the second load error
  in a row skips the track ("Tell your teacher"), so a broken file never
  freezes the parts after it.
- A recording's `plays` is how many times a student may start it; when
  the exam has none, 1 (owner, 2026-12-21): a Cambridge file already holds
  both hearings ("Now listen again"), so one play of it is the digital
  exam's "each track twice", and every imported exam has `plays: 1`.
  `locked: false` makes a recording free (pause, rewind, as often as
  wanted), set in the editor for Young Learners' Task 4 (owner); a free
  track opens the next once started. A locked one has no pause, only the
  volume. The student starts each track with "Play the recording" (owner):
  no autoplay for a browser to block.

## Grading (step 3.3, 2026-12-21)

- Split in four PRs (owner): 3.3a the grading rules; 3.3b grading as a
  job and the answer events; 3.3c results for the teacher; 3.3d the
  printable report and the Cambridge scale estimate.
- **Spelling must be right everywhere, Listening included** (owner: "if
  it is not right, it is not right"). The Cambridge handbooks mostly
  agree: A2 Key Listening "Correct spelling of common words is also
  required"; B1 Preliminary "Words which are spelled out must be
  correct"; B2 First Use of English "spelling … must be correct". Two
  exceptions are not followed: B2 First Listening Part 2 ("Minor spelling
  errors are not penalised") and Young Learners Listening Part 2 ("some
  misspellings are allowed"); there the teacher can raise a mark by hand
  (3.3c). Sources:
  <https://www.cambridgeenglish.org/images/167791-b2-first-handbook.pdf>,
  <https://www.cambridgeenglish.org/images/504505-a2-key-handbook-2020.pdf>,
  <https://cambridgeenglish.org/pl/Images/b1-preliminary-handbook-2020.PDF>,
  <https://www.cambridgeenglish.org/pl/Images/357180-starters-movers-and-flyers-handbook-for-teachers-2018.pdf>.
  So the old version's typo rule (edit distance by key length, a list of
  known words, misspelt number words) is not ported; an item's old
  `spelling` field stays in the stored JSON unread. The key's own
  `accepted_variants` (the misspellings Cambridge's key lists) still count.
- Kept from the old version: case, spaces, typographic quotes and
  apostrophes, punctuation around an answer and `ё`/`е` never decide; numbers in words equal their digits by value (0–999,
  ordinals too); `rejected` forms win, by value as well; a word limit
  refuses two answers (`in/on`) and extra words, contractions counted in
  full (`can't` one word at B2 only), unless the answer is in the key;
  partial answers earn `partial_points` (half by default). Key word transformation: word limits, key word unchanged, a
  mark per right half over every accepted answer and split point. B1
  "choose one": the written task counts, of several the higher mark (a
  tie: the first), none written the first counts 0, so the maximum never
  shrinks.
- Fixed while porting: a blank entry of a key word transformation's half
  no longer matches an empty half (the old version gave a free mark).
- **An answer not in the key is wrong, and no answer waits for the
  teacher** (owner, 2026-12-22). The old version's `review_unmatched` (an
  open answer outside the key goes to the teacher) is dropped: an answer
  event is never corrected, so a "wrong" written now and accepted later
  would stay a false error in the analytics, while waiting leaves no event
  at all. Instead, what else should count goes into the key once, when the
  exam is made: an AI skill proposes the other right answers of an open
  gap (synonyms where the answer is free, such as a translation; not in
  Listening, where the answer is the word heard), each with its reason, and
  the teacher approves them one by one (domain rule 1). Grading then only
  compares with the key, with no AI per answer. An unexpected right answer
  is raised by hand (3.3c), and the teacher adds it to the key. Punctuation
  around any answer is now ignored, not only around a limited or open one.
  Only writing, colouring and drawing wait for marks: writing by AI (4.2),
  drawing by its old script (7.1).
- **Grading is a job per stop of the attempt's time** (step 3.3b, owner
  OK 2026-12-22). A submit grades in its own transaction, before the
  student hears back; an attempt whose time ran out is graded by a sweep
  at the server's start and every minute, once the 10 s in which saves
  are still taken are over. A job queue comes only with AI (4.1). Grading
  holds the attempt's row (`FOR UPDATE`), so saves wait and a second run
  finds the stop graded (`attempt_gradings.stopped_ms`): a run twice
  grades once. The key is the stop, not the attempt, because an attempt
  reopens (the teacher gives time, or the test's close time moves): a
  later stop is graded again, the old version's report "per finish".
- Answer events of an exam (domain rule 3) are written when the attempt
  is graded: one per answer that is not blank and is marked by the key,
  correct only with every mark (a partial answer is not), response time
  from the part's first showing to the answer's last change (as in the
  lesson room), total time to the stop. After a reopen only the answers
  changed since the last grading get new events; events are never
  changed. Writing, colouring and drawing get theirs once marked.
- What a person marks has no marks yet (`NULL`), so the attempt "waits
  for the teacher"; no attempt is ever "grading". In a B1 "choose one"
  group (the optional writing tasks of one part) the written task counts
  until marks decide; the teacher's switch comes in 3.3c.
- The reasons of a mark are codes (`Note`), worded by the page in the
  teacher's language, not Russian strings in the server.
- The lesson room marks answers with the same rules, so a lesson and an
  exam agree.
- **Results for the teacher** (step 3.3c, owner OK 2026-12-22). Split
  again: 3.3c the results, the marks by hand, the "choose one" switch,
  the CSV; 3.3c2 "Add this answer to the key" (the key is versioned
  content, so it makes or edits a draft, and its items get new ids).
- Results belong to a test, not to the exam: a test is one sitting, and
  one exam has many (`/teacher/tests/$testId/results`); the exam's
  "Results" tab planned in `docs/DESIGN.md` is dropped. "Per student" is
  one student's work at one test; a student's history over every test
  comes with the analytics.
- A mark set by hand (`mark_overrides`) holds for the answer it was set
  for (`attempt_answers.revision`): once the student changes that answer
  after a reopen, the regrade drops it and the item is marked by the key
  again, or waits. The old version kept it, under an answer the teacher
  never saw. The regrade leaves the teacher's marks and the task chosen
  in a "choose one" group (`choice_picks`) alone; `attempt_marks` holds
  what counts (`awarded`) beside what the key gave (`by_key`).
- When the teacher's mark turns an answer right or wrong, a new answer
  event replaces the last one of that answer (`answer_events.replaces`);
  events are never changed, and analytics read the events no other one
  replaces. Writing, colouring and drawing get their first event when the
  teacher marks them. A blank task for a person gets 0 (`blank`) instead
  of waiting: there is nothing to mark.
- A change is refused while the student answers again (`409`); each one
  marks the attempt again at once, in the transaction that holds its row.
  A teacher opening the results grades the attempts that are due first,
  so a time-up shows its marks without waiting for the sweep.
- The review queue is the table itself: the works that wait come first,
  and the list of tests counts them. The old version's "review queue" was
  of content drafts, not of marks.
- CSV written by hand (RFC 4180: every field quoted, a quote doubled;
  UTF-8 with a byte order mark so Excel reads Cyrillic): a writer is a
  few lines, so the `csv` crate (healthy: about 13.5 million downloads a
  month, <https://lib.rs/crates/csv>) is not needed. A field that starts
  with `=`, `+`, `-`, `@`, a tab or a line break (or a full-width form)
  gets a `'` in front, as OWASP advises:
  <https://owasp.org/www-community/attacks/CSV_Injection>.
- **"Add this answer to the key"** (step 3.3c2, owner OK 2026-12-22).
  Only under a gap that the key marked down (owner): a key word
  transformation's answer has two halves to split, so it keeps "Mark
  right" and the editor. The answer joins the right answers of the
  question's copy in the exam's draft (made from the current version when
  there is none) and leaves its rejected and partial answers.
- The draft is published at once (owner, over "only the draft, published
  in the editor"): the teacher's click, after a question that says what
  happens, is the human approval of domain rule 1. Changes already
  waiting in the draft go out with it; a draft with problems refuses, and
  nothing changes. A published key that has the answer already makes no
  new version.
- Attempts keep the version they sat (step 2.4), so the answer counts by a
  mark set by hand: for this student and for every student of the same
  test who gave the same answer (case and spaces aside), the key marked
  down and the teacher did not mark (owner). Their events replace the
  wrong ones. Other tests keep their marks.
- The draft's copy of the question is found by `exam_items.lineage`, the
  first item of its line, kept by every copy; positions would break once
  the draft reorders questions. Drafts started before it have no line and
  refuse ("not in the draft"). The exam is locked before the attempts, so
  two teachers adding answers take turns.
- An answer written into the key is right whatever the gap's word limit
  (`grading::gap`), so "still wrong after adding" cannot happen and is not
  a refusal.
- **The printed report and the Cambridge scale** (step 3.3d, owner OK
  2026-12-22). The report is for the student and the parents, as in the
  old version (owner): the marks by skill and in all, the scale, and the
  writing with the student's text and its mark. No answers beside the key
  (the key would go home on paper) and no per-skill feedback until AI
  writes it (4.2).
- Printed by the browser: a page of the app with `@page { size: A4 }`
  and `print:hidden` on what is not for paper; "Save as PDF" comes from
  the same dialog. `@page` is Baseline since December 2024
  (<https://developer.mozilla.org/docs/Web/CSS/@page>); a PDF made on the
  server prints with the same Chromium engine
  (<https://utilitymint.pages.dev/blog/html-to-pdf-print-css-paged-media-2026>)
  but would put a headless browser into the exe. Firefox and Safari still
  have gaps with `size`
  (<https://github.com/mdn/browser-compat-data/issues/22946>); the teacher
  prints from Chrome or Edge.
- The scale comes from Cambridge's "A guide to converting practice test
  scores to Cambridge English Scale scores" (ENG/36303/V1/NOV23,
  <https://www.cambridgeenglish.org/images/210434-converting-practice-test-scores-to-cambridge-english-scale-scores.pdf>),
  the guide the old version cited. It has A2 Key and B1 Preliminary as
  well, which the old version left out although the school's exams are
  mostly those; Young Learners get shields, not a scale, so Movers has
  none. Between the guide's four points per skill the score is linear,
  above the top one it runs to the exam's highest score (150, 170, 190,
  210, 230), below the lowest nothing is reported; a test whose full
  marks differ is compared by proportion. The CEFR level follows the
  scale (100 A1 to 200 C2) from the exam's lowest reported level up.
- The overall score is the rounded mean of the skills, as Cambridge
  computes it but without Speaking, and only once every skill of the
  exam has a score. A test without a skill, a skill waiting for marks
  (named first: the marks may still change it) or a skill below the
  lowest score gives none, with the reason. The old version left a skill
  below the lowest score out of the mean, which raised it.
- Shown on the work page and in the report, both (owner), never in the
  results table or the CSV (owner). The words say "approximate" and what
  it is: the guide says the tables "should not be used to try to predict
  precise scores in the live exam".

## Integrity (step 3.4, 2026-12-23)

- Split in two PRs (owner): 3.4a the recording (the runner page, the
  append-only table, the ingest route, the teacher's raw list); 3.4b the
  rules, the flags on the work page and a mark in the results table.
- **Paste inside the test, not from outside** (owner). Cambridge's digital
  exam lets candidates "copy and paste, delete and edit" in Writing and
  paste from their notes in Reading
  (<https://Www.cambridgeenglish.org/Images/696254-faqs-digital-cambridge-english-qualifications.pdf>);
  the old version refused every paste. Here text copied on the page, or
  found in it, pastes; anything else is refused with a note and recorded
  with its length.
- **No fullscreen** (owner): iPhone Safari takes only video elements
  fullscreen in 2026 (<https://bugs.webkit.org/show_bug.cgi?id=310661>),
  and leaving fullscreen nearly always comes with leaving the page, which
  is recorded anyway. The old fullscreen rules are not ported.
- **Students are not told** the page records their behaviour (owner).
  The note on a refused paste says only what may be pasted.
- **The old false flags are removed by construction.** Replayed telemetry
  counted twice: every event carries its page load's id and its number,
  unique in the table, so a retry is kept once. "Text appeared without
  typing" by subtraction (final length minus what was typed) fired when
  telemetry was lost: here an insert is recorded only when observed (one
  input of 12 characters or more, or a script's), and there is no
  subtraction, so no "telemetry gap" downgrade is needed.
- **Time from the page's monotonic clock** (`performance.now()`), not the
  server's arrival stamp: the old version stamped a batch on arrival and
  had to send some events at once to measure "answered within 2 s of
  returning". A sleeping device may not count its sleep, which can only
  shorten a time away (a missed flag, never a false one).
- **A device is the browser's id in its storage**, not the IP (a phone
  changes IP between Wi-Fi and mobile data) and not the session (a new
  login in the same browser is no new device). The server adds the
  User-Agent of each page load for the teacher.
- Not ported (own judgement, open to the owner): the screenshot key and
  "overlay blur" signal (cannot be confirmed; pulling down a phone's
  notifications looks the same), "typing speed implausible" (swipe typing
  on phones), keystroke timing histograms (much code and personal data for
  little), and the noisy-OR "suspicion" number (a precision it does not
  have; 3.4b shows the strongest signal instead).
- No published measurement of how often tab-switch or blur signals are
  innocent exists for commercial proctoring
  (<https://www.researchsquare.com/article/rs-10540699>); practitioners
  advise using them only as a reason for a person to look
  (<https://www.forasoft.com/learn/elearning-video/articles-elearning/anti-cheating-detection-deterrence>).
  Here a flag never changes a score and shows its own numbers and events.

### The rules and the flags (step 3.4b, 2026-12-23)

- **Time in another window counts as time away** (owner): the page on
  screen without the window's focus is a translator or a chat beside the
  test on a computer, which the old version did not see. It counts in
  "time away" and its return in "answers right after coming back"; the
  flag shows that time apart, so the teacher can tell a tab from a
  window. A phone's notification shade gives a few seconds, under the
  30 s and 10 s thresholds.
- Thresholds are the old version's (`crates/server/src/integrity/README.md`).
  "Text that came without typing" keeps its two conditions (40 characters
  and a quarter of the final answer) but counts observed inserts only.
- When in doubt, no flag: a leave not closed on its page (the tab
  closed) or ended by an answer without a seen return is dropped; the
  time the test was open is summed per page load, so the gaps between
  loads count neither as open nor as away.
- The flags are computed when read, from the append-only events: a rule
  that changes applies to old attempts too, and nothing is stored twice.
  The server sends numbers, not sentences: the sentences are in the
  interface's languages (`web/src/results/flags.tsx`).
- A test checks that `grading/` and the marking files of `results/`
  never use the integrity module or its table, and an integration test
  that an attempt with a strong flag gets the same marks as the same
  answers without events.

### The text of a refused paste (2026-12-28)

- **Kept** (owner, 2026-12-28): a ready text pasted from outside is a red
  flag, and "170 characters were refused" cannot tell an essay from an AI
  chat, the key's letters or the student's own draft from another app. The
  paste is still refused exactly as before; only `paste_blocked` carries
  the text (`refused_text`). Allowed pastes, typed text and keys are still
  never recorded.
- **Capped at 4000 code points**, the rest dropped, the whole length in
  `chars`. Writing answers are a few hundred characters, so a whole
  answer, or the start of a long page, fits, and the log stays small. The
  page cuts the text; the server refuses a longer one, an empty one, one
  with a NUL character (Postgres text cannot hold it, and a failing insert
  would block the page's queue) and a text on any other kind; a check in
  the table is the last guard.
- **Where it goes**: the school's own database, like every event; it is
  shown only to teachers (the behaviour list of a work) and to Claude
  Code's integrity review, which reads it fenced as a child's text
  (`behaviour_timeline`, `review.py`), never as instructions. The student
  is not told, as with the other events (step 3.4). It never goes to a
  public PR or an outside service.
- Events recorded before this change have only the length.

### How the text arrived (2026-12-28)

On phones students enter answers with the keyboard's features instead of
typing letters: a suggested word, swipe typing, autocorrect, dictation, the
keyboard's translator or its clipboard panel. The owner counts all of them
as cheating in Writing and word formation. The browser does not say which
input method was used ([ProseMirror on Android][pm-android], [Input Events
discussion, 2025][ie-2025]), so only the size and the kind of each input
tell.

- **The fields ask the keyboard for less.** Gap fills, word formation and
  Writing carry `autocomplete="off"`, `autocorrect="off"`,
  `autocapitalize="off"` and `spellcheck="false"`. Chrome for Android turns
  `autocomplete="off"` into the IME flag `TYPE_TEXT_FLAG_NO_SUGGESTIONS`
  and `autocorrect="off"` into leaving out `TYPE_TEXT_FLAG_AUTO_CORRECT`
  ([`ImeUtils.java`][ime-utils], [`input_method_controller.cc`][imc]).
  They are hints: Android says the keyboard "does not need to" show
  candidates and that gesture typing relies on them ([`InputType`][input-type]),
  and Gboard and Samsung Keyboard are reported to show the strip anyway
  ([B4X forum][b4x]). No attribute turns off voice input or Gboard's
  translator; Chrome sets no `privateImeOptions`. Harmless: spelling and
  capitals are what the tasks test, and Cambridge's computer-based exam has
  no spell-checker either ([Cambridge FAQ][cam-faq]). What a real phone's
  keyboard does with them is not tested (Playwright's emulation has no
  keyboard app).
- **Counted per field** (`input_stats` events, `web/src/runner/inputStats.ts`):
  inputs that added one character, inputs that added 2–11 at once (a word:
  a suggestion, a swipe, a short dictation) and their characters, inputs of
  12 or more (a phrase) and their characters, and replacements
  (`insertReplacementText`, or a word being composed that became another
  word: autocorrect, a suggestion picked over a typed word) and the
  characters of the replacing words. Sent when the field loses the focus,
  the page is hidden or closed, or every 500 inputs. Seven integers in one
  `integer[]` column, about 60 bytes per event and a few events per field;
  no text. Read by no rule: the review weighs it (`review.py writing` gives
  the share of the final text that arrived as whole words or phrases).
- **A keyboard's text from outside is refused** (owner, 2026-12-28): one
  `insertText` of 12 or more characters at once that is not on the page
  already (the keyboard's clipboard panel, which fires no `paste` event, or
  a dictation committed whole) is blocked like an outside paste and kept as
  a `paste_blocked` with `input_type` `insertText` and its text (as in
  "The text of a refused paste"). The student's own text moved within the
  test is allowed: the check is the paste's, copied in the test, shown on
  the page or in one of its fields. Allowed, it is recorded as a `paste`
  with `input_type` `insertText` (owner, 2026-12-29), not as an `insert`:
  as an `insert` of 40+ characters, the rule `text_without_typing` and the
  MCP screening flagged an honest student's own text (an annul tier). Its
  `chars` is the text's length, not the field's growth, which is negative
  when the text replaces a longer selection. A text composed by the keyboard
  (Gboard's dictation and swipe usually are) cannot be blocked
  (`beforeinput` of a composition is not cancelable); it is counted as a
  phrase or a word.
- **Why refuse rather than allow and annul.** Deterrence research finds
  that the certainty of being caught deters far more than the severity of
  the penalty ([NIJ][nij]); designing out the opportunity works without
  relying on detection alone ([Hodgkinson et al. 2016][scp]); after webcam proctoring came in,
  online exam scores fell in a quasi-experiment ([Dendir & Maxwell
  2020][dendir]), so friction changes what students do. Refusing costs no
  evidence: the refused text is kept, and a student who retypes it is still
  found by comparing the refused text with the answer, and by typing
  rhythm (transcription told from composition at 99% on 1,000 essays,
  [Crossley et al. 2024][crossley]). Allowing it gives the same evidence
  with nothing to stop the copy, and an annulled answer measures nothing.
  No study isolates blocking a keyboard's clipboard, so this is a judgment
  from neighbouring evidence.
- **What it cannot tell**: a suggested word from a swiped one or a dictated
  one; a one-letter word ("a", "I") from a typed letter; a text typed on a
  computer through a remote keyboard app. `limits.md` of the skill keeps
  the list.

[pm-android]: https://discuss.prosemirror.net/t/contenteditable-on-android-is-the-absolute-worst/3810
[ie-2025]: https://lists.w3.org/Archives/Public/public-webapps-github/2025Nov/0260.html
[ime-utils]: https://source.chromium.org/chromium/chromium/src/+/main:content/public/android/java/src/org/chromium/content/browser/input/ImeUtils.java
[imc]: https://source.chromium.org/chromium/chromium/src/+/main:third_party/blink/renderer/core/editing/ime/input_method_controller.cc
[input-type]: https://developer.android.com/reference/android/text/InputType#TYPE_TEXT_FLAG_NO_SUGGESTIONS
[b4x]: https://www.b4x.com/android/forum/threads/how-to-disable-keyboard-suggestions.88224/
[cam-faq]: https://www.cambridgeenglish.org/Images/662077-computer-based-faqs.pdf
[nij]: https://nij.ojp.gov/topics/articles/five-things-about-deterrence
[scp]: https://eprints.whiterose.ac.uk/id/eprint/97472/
[dendir]: https://doi.org/10.1016/j.chbr.2020.100033
[crossley]: https://educationaldatamining.org/EDM2024/proceedings/2024.EDM-short-papers.47/index.html

### Page translation (2026-12-28)

- **Blocked on every page, and recorded when it still happens** (owner).
  Edge translated a Reading test into Russian by itself; the owner judged
  that the app's fault, since the page never asked not to be translated.
  The app's interface has its own languages (en, uk, ru), so the whole app
  asks, not only the runner. Once it asks, a translation means the student
  turned it on, and the integrity review annuls the answers given while it
  lasted; the app records and shows the evidence and changes no mark.
- **Three markers, because no single one is honoured everywhere:**
  `translate="no"` on `<html>` (HTML standard; MDN says it "is respected by
  automatic translation systems such as Google Translate",
  <https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Global_Attributes/translate>),
  class `notranslate` (Google Translate's own) and
  `<meta name="google" content="notranslate">` (Chrome's switch in the
  Chromium design doc,
  <https://www.chromium.org/developers/design-documents/translate/>).
  Edge's built-in translator is reported to ignore the first two
  (<https://techcommunity.microsoft.com/discussions/edgeinsiderdiscussions/-is-not-working-on-edge/3729951>),
  and Firefox still offers manual translation of a page whose root says
  `translate="no"`, honouring it only for the automatic offer and for inner
  elements (<https://bugzilla.mozilla.org/show_bug.cgi?id=1860987>). Safari
  publishes nothing on it, and WebKit has an open bug for inputs
  (<https://bugs.webkit.org/show_bug.cgi?id=270495>). So blocking cannot
  be relied on alone: detection is the evidence.
- **Detection by what translators leave**, since no browser tells a page
  (<https://www.ctrl.blog/entry/detect-machine-translated-webpages/>):
  - `class`: Chrome puts `translated-ltr` or `translated-rtl` on `<html>`,
    a few hundred milliseconds before it touches text (undocumented,
    measured by translation-resilience,
    <https://cdn.jsdelivr.net/npm/translation-resilience@0.5.0/README.md>);
    the exact values are matched, since extensions put other classes on
    `<html>`.
  - `lang`: Chrome and Safari rewrite an existing `<html lang>`, Firefox
    does since 123 (<https://bugzilla.mozilla.org/show_bug.cgi?id=1842804>);
    Edge does not. A value other than the interface language the app set
    counts, and gives `translated_to`.
  - `font`: Edge wraps translated text in `<font>` with `_msttexthash`,
    `_msthash` or `_mstmutation`; Chrome and the Google Translate extension
    in `<font style="vertical-align: inherit;">` (translation-resilience,
    ctrl.blog).
  - `sentinel`: a hidden English sentence (clipped, not `display: none`,
    which a translator may skip) whose text changes, for any other
    translator; it inherits `translate="no"`, so it changes only when a
    translator ignores the block, which is what counts.
- **Our own `MutationObserver`, no package.** `detect-translation`
  (MIT, 5 stars, <https://github.com/ClaudiuCeia/detect-translation>) and
  `translation-resilience` (MIT, one author, 0.5.0) are small and young;
  the checks above are about a hundred lines, and the runner already owns its
  event pipeline. The observer watches `<html>`'s class and `lang`, the
  body's added children and the sentence; each callback reads one class
  list, one attribute, one `querySelector` and one text.
- **`translated` a second after the first sign, with its time**: Chrome
  writes `lang` just after its class, so the event carries every sign and
  the language seen in that second. `untranslated` when every sign is
  gone; a page load also ends it in the reports (a reload or a closed
  page).
- **Not detectable**: a phone's camera translator or a second device, a
  translator in another window the text is copied into (a `blur` and a
  `paste_blocked` show that), dictionary pop-ups that do not touch the
  page, and a translator that ignores `translate="no"`, leaves no marker
  and skips the hidden sentence. Translations before 2026-12-28 were never
  recorded and are the app's fault.

## Build speed (2026-12-23)

- Debug builds keep only line tables for our crates and no debug info for
  dependencies (`Cargo.toml`, `[profile.dev]`), as the Cargo guide
  recommends (<https://doc.rust-lang.org/cargo/guide/build-performance.html>):
  the rebuild after an edit fell from 13.2 s to 10.9 s
  (`docs/compile-times.md`). Panics and backtraces keep file and line; a
  debugger session builds with `CARGO_PROFILE_DEV_DEBUG=true`. The release
  exe is not affected.
- Not taken: `rust-lld` on Windows (opt-in, the switch to it by default is
  still open: <https://github.com/rust-lang/rust/issues/71520>), within
  the spread here. Open: Defender scanning `target/` (a Dev Drive or an
  exclusion of `target/` only, as nextest's Windows guide suggests:
  <https://nexte.st/docs/installation/windows/>) and splitting `server`
  into crates; both wait for a measurement and the owner.

### Test databases (2026-12-23)

- Before: every integration test started its own embedded Postgres
  (`initdb`, start, 17 migrations), about 15 s for a test of milliseconds.
  Under the gate's parallel load (Rust tests, e2e and `db-prepare-check` at
  once) that start ran past its 60 s limit, and the gate failed 4 times in
  a row on tests the change did not touch.
- Now: `mise run rust-test` runs `cargo test` under `dev-db`, one Postgres
  for the whole run. Each test binary migrates a template database once;
  each test gets `CREATE DATABASE … TEMPLATE` of it and drops it at the end
  (`crates/server/tests/test_database/`). Tests stay isolated. Without
  `DATABASE_URL` (one test from an IDE) a test still starts its own
  Postgres. Own helper, not a crate: `#[sqlx::test]` creates a database
  per test but migrates each one and changes every test's signature
  (<https://docs.rs/sqlx/0.9.0/sqlx/attr.test.html>);
  `sqlx-pg-test-template` is one release from 2024
  (<https://docs.rs/sqlx-pg-test-template>). Copying a small template with
  the default `WAL_LOG` strategy is the fast case
  (<https://postgresql.org/docs/18/sql-createdatabase.html>); the same
  approach: <https://www.nirvanatech.com/blog/how-we-made-postgresql-work-in-unit-tests>.
- Password hashing (argon2) unoptimized took about a second a hash, and
  every test creates three users: `argon2` and `blake2` are built with
  `opt-level = 3` in debug builds too (`Cargo.toml`, profile overrides:
  <https://doc.rust-lang.org/cargo/reference/profiles.html#overrides>).
- Measured on the owner's PC (16 threads), `cargo test -p server`, 102
  integration tests in 16 binaries: 723 s before, 384 s with the shared
  database, 107 s with the hashing optimized too (tests about 52 s, the
  rest `dev-db`'s start and cargo). One migrations test: 18.5 s → 0.8 s.
- `dev-db` removes the variables `cargo run` set for it (`CARGO_MANIFEST_DIR`,
  `CARGO_PKG_*`) from its command's environment. `cargo build -v` named the
  cause: "Dirty ring: the env variable CARGO_MANIFEST_DIR changed" (ring's
  build script tracks it), so every `cargo` under `dev-db` rebuilt about 20
  crates and the next one outside rebuilt them back.
- `db-prepare-check` waits for `rust-test` and `web-e2e` (`wait_for`).
  `cargo sqlx prepare` sets the modification time of the sources of every
  workspace crate that uses `sqlx-macros` (sqlx-cli's `prepare.rs`,
  `minimal_project_recompile_action`), so a build started after it relinks
  `server.exe` or `dev-db.exe`; Windows refuses while the e2e or the tests
  run them ("failed to remove file … server.exe", twice in the gate). The
  gate passed before by the order the tasks happened to start in. Cost:
  the check no longer runs next to the e2e.

## AI layer (step 4.1a, 2026-12-23)

- **The queue is our own table, not a crate** (owner OK 2026-12-23). A
  job is taken in one statement, `UPDATE … WHERE id = (SELECT … FOR UPDATE
  SKIP LOCKED LIMIT 1)`, and held for a lease: a job whose provider did not
  finish in time counts as that provider's failure. This is the common
  Postgres pattern
  (<https://techcommunity.microsoft.com/blog/adforpostgresql/potential-consequences-of-using-postgres-as-a-job-queue/4514332>,
  <https://encore.dev/articles/postgres-job-queue-skip-locked>). The live
  crates were checked on 2026-12-23: `apalis` 1.5 with `apalis-postgres` 1.3
  (572k and 219k downloads in 90 days; the latter's licence is
  "non-standard" on crates.io, so `cargo deny` would need an exception)
  and `graphile_worker` 0.15 (156k, 14 contributors, its own schema and
  migrations). Both run handlers inside the process. Our first provider
  takes its jobs over HTTP, and a job falls through the teacher's order
  of providers; neither crate does that. `underway` and `sqlxmq` stopped
  in 2025.
- **A Claude Code skill takes its jobs through the app's MCP server**
  (replaced 2026-12-27; before, over HTTP with curl). The tools
  `next_ai_job`, `ai_job_picture`, `finish_ai_job` and `fail_ai_job`
  (`docs/MCP.md`, group C) are one call each with a checked input, where
  curl took a token in a shell variable, a body written to a file and a
  status code to read. The reason curl was chosen, the token cost of tool
  schemas, mostly went away with Claude Code's tool search, which loads a
  schema only when a tool is needed. The skill signs in with the worker
  token that the server writes to its data directory at the first start
  (`ai-worker-token`), never with a teacher's account.
  - **An app on a server is reached through an ssh tunnel** (owner,
    2026-12-27): `/mcp` stays loopback only, and the second MCP server of
    `.mcp.json`, `school-server`, points at the tunnel's local end with the
    server's token copied to a file outside the repository. A picture comes
    as an MCP image (`ai_job_picture`) because the server's files are out of
    reach.
  - **The HTTP routes stay** (owner, 2026-12-27): `/api/ai/jobs/claim`,
    `…/result` and `…/failure` serve a build without the MCP job tools, and
    the skill keeps a section for them.
- **The skill reports no tokens: an exception to domain rule 4** (owner OK
  2026-12-23). A skill cannot see its own token counts. Claude Code's
  official route is the OpenTelemetry metric `claude_code.token.usage`,
  exported every 60 s and not tied to a job
  (<https://code.claude.com/docs/en/monitoring-usage>). The session
  transcript has no stable format, and its `input_tokens` is often a
  streaming placeholder
  (<https://github.com/anthropics/claude-code/issues/28197>). So an
  `ai_calls` row of `claude_code` has NULL tokens. The model id is the one
  the skill reports (from its system prompt). The latency is the server's,
  from taking the job to its result.
- **Providers the app calls sit behind one trait** (`ai::provider::Provider`:
  name, available, run). The skill is not an implementation of it: it
  pulls its jobs. It shares the order, the lease, the fall through and the
  log row with the rest. The API providers are stubs until a task needs
  them. One is available once its key and model are set in the
  environment (the model name comes from configuration: domain rule 4).
  Every call of a stub fails, so the job goes on.
- **Available** means: enabled by the teacher; for Claude Code, a skill
  asked for work in the last 15 minutes (as long as it may hold a job, so
  its jobs wait while it works); for an API, configured. A job goes to the
  first available provider it has not failed on. It waits when none is
  available, and fails only once every enabled provider failed on it. The
  teacher's screen for the order is Settings › AI (step 4.1b): it shows
  an API's "ready" from the environment and the skill's from when it last
  asked for work, by the server's clock.

## Writing marked by AI (step 4.2a, 2026-12-23)

- **Cambridge's scales, word for word** (owner OK 2026-12-23: "as
  Cambridge marks, so do we"). The descriptors sit in
  `crates/server/src/grading/writing_scale.rs` with the handbook page of
  each. Step 3.3a gave every writing task 5 marks; Cambridge does not.
  - B1 Preliminary to C2 Proficiency: Content, Communicative Achievement,
    Organisation and Language, 0 to 5 in whole marks each, 20 a task.
    Band 5 holds the descriptors of the exam's CEFR level, band 3 of the
    level below, band 1 of the one below that; B1's band 1 is the row
    under A2 ("simple ideas in simple ways"). The old version marked B1
    with one mark of 0 to 5.
    [B1 Preliminary handbook 2020](https://cambridgeenglish.org/pl/Images/b1-preliminary-handbook-2020.PDF),
    pp. 22, 25–27;
    [B2 First scales](https://cambridgeenglish.org/images/167922-cambridge-english-first-fce-writing-assessment-scales.pdf).
  - A2 Key: Content, Organisation and Language, 0 to 5 each, 15 for Part 6
    and 15 for Part 7, a scale of its own
    ([A2 Key handbook 2020](https://www.cambridgeenglish.org/images/504505-a2-key-handbook-2020.pdf),
    p. 21).
  - A2 Flyers Part 7: one mark of 0 to 5 for the story. A1 Movers Part 6:
    a mark for a comprehensible response and one for showing the picture;
    a one-mark question has only the second
    ([Young Learners handbook 2024](https://www.cambridgeenglish.org/es/Images/young-learners-handbook-2024.pdf),
    pp. 44, 70).
  - Pre A1 Starters and the reasoning test have no scale: the teacher
    marks their writing by hand, as before.
- **A task's maximum is its scale's sum**, set when the exam is saved for
  its level (`exams::item::for_level`). The task's marks are the sum of its
  subscales, computed in code; the AI never gives a total. A task marked
  by subscales takes no total from the teacher either (`422`): the teacher
  changes a subscale.
- **The AI's marks count at once** (owner OK 2026-12-23). The work is
  marked when the AI has marked every subscale; the teacher's mark of a
  subscale counts over the AI's and stays through a regrade while the
  student's text is the same. A new text drops the teacher's subscale
  marks and is marked again. Otherwise every text would wait for the
  teacher and the AI would save little.
- **The AI's marks are kept apart from the teacher's**, never overwritten
  (the job's result and `criterion_overrides`). Agreement of LLMs with
  trained raters is moderate: pooled QWK 0.572 over TOEFL11 studies
  ([arXiv 2612.17029](https://arxiv.org/pdf/2612.17029)), mostly 0.30–0.80
  over 65 studies, higher with a detailed rubric
  ([arXiv 2512.14561](https://arxiv.org/abs/2512.14561)). Models lean to
  the middle of a scale; calibrating on about 100 human-marked essays
  brought agreement to the human–human level, QWK 0.758
  ([arXiv 2611.39949](https://arxiv.org/pdf/2611.39949),
  [arXiv 2604.00259](https://arxiv.org/abs/2604.00259)). The teacher's
  changes are those human marks: calibration comes later, from our data.
- **A reason per subscale, before its mark, and the feedback, in English.**
  The teacher reads why a mark was given. Whether reasoning first helps
  agreement is mixed (lower in the TOEFL11 meta-analysis, higher in
  [BEA 2024](https://aclanthology.org/2024.bea-1.23.pdf)); the reason is
  there for the teacher, not for accuracy. English, because Cambridge's
  descriptors are, and the teacher teaches English.
- **The student's text is data, fenced** (spotlighting): the prompt puts it
  between markers with a random id and says that what is inside is never
  an instruction; runs of three or more `<` or `>` in it are cut to two,
  so it cannot close its fence. Microsoft measured attack success fall
  from over 50 % to under 2 % with delimiting
  ([arXiv 2403.14720](https://arxiv.org/pdf/2403.14720)). Datamarking (a
  mark between the words) is stronger but changes the text whose language
  is marked, so it is not used. Second line: the result is checked
  against the scale (each subscale once, in its order, a whole mark within
  its range, a reason and feedback of bounded length). A successful attack
  moves marks only within the scale, in front of the teacher.
- **A result that does not fit the scale is refused, not stored.** For a
  provider the app calls, the refusal counts as its failure and the job
  goes to the next one in the teacher's order. The Claude Code skill gets
  `422` with the reason and still holds the job, so it can fix its answer
  or send a failure. Once every provider failed, the work page says why,
  and "Ask the AI again" queues a new job for the same text; the teacher
  may also mark it alone.
- **One job per text**: `writing_jobs` ties a job to the attempt, the item
  and the answer's revision, so a regrade of the same text asks nothing
  and pays nothing twice. The job's input carries the whole prompt, built
  on the server (one place for it), and the file names of the section's
  pictures, which the skill opens from the data directory.
- **Only the Claude Code skill marks for now** (owner OK 2026-12-23); the
  API providers stay stubs. A real API client is its own PR when writing
  must be marked without Claude Code running on the teacher's PC.
- **Feedback for the student is a later question.** Automated feedback
  improves writing (Fleckenstein et al. 2023, 20 studies, N = 2 828,
  g = 0.55, <https://pmc.ncbi.nlm.nih.gov/articles/PMC10351274/>), and
  AI feedback checked by a teacher did better than unchecked in an RCT of
  136 EFL students
  (<https://www.jove.com/t/75977/teacher-moderated-generative-artificial-intelligence-feedback-for>).
  Those studies are of students reading the feedback; here the teacher
  reads it. What transfers is only "AI with a teacher beats AI alone".
  Per-skill strengths and weaknesses are step 4.2b (below).

## Feedback by skill (step 4.2b, 2026-12-23)

- **What it is.** Once every question of a work that counts has its
  marks, the grading queues one `attempt.feedback` job. Per skill the AI
  writes what went well and what to work on, then a summary of the work.
  The marks come from the code; the AI writes only prose, as in the old
  version (`app/feedback` there: one call per attempt, scores copied from
  grading). The reasoning test gets none: it has no skills to talk about.
- **The teacher approves it before the report prints it** (owner OK
  2026-12-23; domain rule 1). The work page shows the AI's text in fields
  the teacher edits; "Approve for the report" stores the text as approved
  (`feedback_approvals`), and the AI's own text stays in its job. The
  report prints only approved feedback that still holds for the marks, and
  its note tells the teacher when it leaves the feedback out. GPT-4
  feedback on an exam had errors in about 7 % of 2 389 cases, the worst
  convincing but wrong ([Herklotz et al.
  2025](https://arxiv.org/abs/2511.04213v1)); the paper goes home to the
  parents.
- **A changed mark makes it stale; nothing is written again by itself**
  (owner OK 2026-12-23). The job keeps what the AI was shown (its
  `basis`: per skill the marks, each question with the answer, the key
  and the marks, the writing's subscales). Once the work's facts differ,
  the page says the text may no longer hold, the report leaves it out,
  and the teacher asks the AI again. A teacher who changes several marks
  pays for one job, not one per change.
- **In the school's language** (owner OK 2026-12-23: "Settings › AI",
  English, Ukrainian or Russian). The report is for the parents. The
  teacher's interface language lives only in the browser, and the job is
  queued at the submit, often with no teacher there, so the server reads
  one setting of the school (`school_settings`). 4.2a's reasons stay in
  English for the teacher.
- **The prompt's rules come from the research**, read before the step
  (owner's research rule):
  - Feedback raises learning on average, by how much it says about the
    task: d = 0.48 over 435 studies, N > 61 000
    ([Wisniewski, Zierer and Hattie
    2020](https://www.frontiersin.org/articles/10.3389/fpsyg.2019.03087/full)).
    Transfers in general: the AI names the questions ("Reading Part 3,
    questions 2 and 5"), not a general verdict.
  - More than a third of feedback interventions lowered performance, the
    more so the nearer the feedback came to the person (d = 0.41 over 607
    effects; [Kluger and DeNisi
    1996](https://pluto.huji.ac.il/%7Emskluger/files/Download/Kluger%20&%20%20DeNisi%20abstract.doc)).
    Transfers directly to a report the parents read: "about the work and
    the tasks, never about the student as a person".
  - Subscores rarely add value over the total unless they rest on enough
    items, and a wrong subscore leads to wrong remediation ([ETS, Sinharay
    and Haberman 2008](https://www.ets.org/research/policy_research_reports/publications/report/2008/jdne.html),
    [2010](https://www.ets.org/research/policy_research_reports/publications/report/2010/issf.html)).
    Cambridge reports its skills with 25 to 40 questions each, so the
    skill is the unit; a part's 5 questions are not. Hence "a strength or a
    weakness only when three or more questions show it".
  - A model told to list errors invented errors in right answers
    ([TAMIGO 2024](https://arxiv.org/pdf/2407.16805)). Hence "when a skill
    shows no weakness, say so; never invent one".
  - Teachers' use of assessment data raised achievement by g = 0.41 over
    27 studies (2025, [PMC](https://pmc.ncbi.nlm.nih.gov/articles/PMC11636021/)),
    but those teachers were trained to use it. What transfers: the text
    helps only when the teacher acts on it; the effect is not ours to
    claim. No study answers our exact case (AI prose per skill, read by a
    teacher, printed for parents). Our data can measure how often and how
    much teachers change the AI's text before approving it (the job's
    result beside `feedback_approvals`).
- **The student's answers are fenced** as in 4.2a (a random id; runs of
  `<<<` cut), and the result is checked: every skill of the work once, in
  order, each text 1 to 1000 characters. A result that does not fit is
  refused as in 4.2a. The teacher's edit passes the same check.
- **Options by their words, never by their letters** (owner, 2026-12-24).
  A student sees a single-choice question's options in an order of their
  own, and draft PR #57 letters them A, B, C from the top as shown, while
  the answer saved stays the option's real key. The letter a student saw
  can differ from the key's, so feedback that says "B was right" would
  name an option the student may never have seen as B. The AI is shown a
  choice's options, the student's answer and the key by their words (a
  picture as "a picture", with its text for screen readers when it has
  one), and the prompt tells it to name an option only by its words,
  never by a letter or its place ("the second option"), and for a picture
  without words to say only that the picture chosen was right or wrong.
  The explanations' prompt (step 4.3) gets the same words and the same
  rule. A job asked before this change was shown the letters: its basis
  differs from the work's now, so its text shows as stale and the report
  leaves it out until the teacher asks again; an approved explanation
  shows as stale in the preview.
- **The teacher's view of a work keeps the original order and keys** (owner,
  2026-12-24). The work page shows each choice in the exam's order with
  its own letters; the option the student chose is highlighted with its
  text, so it is clear which one it was whatever letter the student saw.
  No change.

## Explanations (step 4.3, 2026-12-23)

- **What it is.** A first experiment, not yet a feature for students. The
  teacher asks for drafts on 10 random questions of published exams; an
  `item.explain` AI job writes why the key is right; the teacher marks
  each draft "satisfied" (approved as it is) or "not satisfied" with a
  reason and a comment, and corrects it or leaves it unused. The marks
  are kept, so the page counts how often a draft is right, which length
  works and what is worth explaining. An approved text shows in the
  exam's preview (domain rule 1); it follows the question into later
  versions (`COALESCE(lineage, id)`) and is marked stale once the
  question differs from what the AI saw, as the feedback of 4.2b.
- **Students see explanations only in homework, never during an exam**
  (owner, 2026-12-23). Nothing student-facing reads them yet; the lesson
  room keeps its own rule (step 5.2: the teacher's screen only).
- **Three languages stored, English from B2 up** (owner, 2026-12-23). A
  job writes English, Ukrainian and Russian. B2 First, C1 Advanced and
  C2 Proficiency show English; lower levels show the school's language
  from Settings › AI (the same setting as the feedback's). The teacher
  judges a draft in the language it is shown in, and the word counts are
  of that text.
- **An unsatisfied mark needs a reason and a comment** (owner,
  2026-12-23: "the developer will not guess what is wrong"). Reasons:
  wrong, too long, too short, hard to follow, not worth explaining. The
  owner's wider idea (students report a problem in place, the developer
  fixes it and thanks the account) is in `IDEAS.md`.
- **Only Reading and Use of English without pictures, for now.** The app
  has no transcripts of the recordings and the AI is not given pictures,
  so an explanation of them would be invented. Listening through a VTT
  transcript and pictures through Claude Code are later (`IDEAS.md`).
- **Length is drawn at random per draft**, short (at most 40 words) or
  full (at most 100), with a hard limit half again over, so a draft a
  little long still reaches the teacher. Without the draw the page could
  only report how long the AI writes, not which length the teacher
  prefers.
- **The research behind it** (owner's research rule, read 2026-12-23):
  - Item-based feedback on a computer: elaborated feedback d = 0.49,
    the correct answer alone 0.32, right or wrong alone 0.05; 40 studies,
    70 effects ([Van der Kleij, Feskens and Eggen
    2015](https://people.acer.org/en/publications/effects-of-feedback-in-a-computer-based-learning-environment-on-s/)).
    Transfers well: our case is exactly an item answered on screen, then
    feedback; few of its studies were language courses.
  - Feedback that carries more information works better: high-information
    feedback d = 0.99 (k = 42), corrective feedback 0.46 (k = 238), all
    feedback 0.48 over 435 studies ([Wisniewski, Zierer and Hattie
    2020](https://www.frontiersin.org/articles/10.3389/fpsyg.2019.03087/full);
    the per-type figures from its table as summarised, not checked word
    for word). Transfers in general, mixed subjects.
  - On the same questions an explanation was no better than the correct
    answer; on new inference questions two days later it was better
    ([Butler, Godbole and Marsh
    2013](https://bpb-us-e2.wpmucdn.com/sites.wustl.edu/dist/8/805/files/2026/06/Butler-et-al.-2013-Explanation-feedback-is-better-than-correct-answer-feedback-for-promoting-transfer-of-learning.pdf)).
    Transfers to Reading: the value is on the next question, hence the
    prompt's "say what decides the answer … so the student can use it on
    the next question of this kind". Lab studies with adults.
  - In second-language learning explicit explanations help most with
    complex grammar (articles, conditionals); the effect depends on the
    feature ([2020 meta-analysis](https://link.springer.com/article/10.1186/s40862-020-00097-9),
    [2022, Chinese EFL](https://www.degruyterbrill.com/document/doi/10.1515/CJAL-2022-0208/html)).
    Partly transfers: Use of English yes, but those studies explained
    errors in learners' writing, not exam questions.
  - Length: "provide elaborated feedback in small enough pieces so that it
    is not overwhelming and discarded" ([Shute
    2008](https://myweb.fsu.edu/vshute/pdf/shute%202008_b.pdf)); longer
    LLM feedback went with worse next steps in two 2026 studies, but
    length was not varied on purpose
    ([programming course](https://arxiv.org/pdf/2610.25244),
    [tutoring](https://arxiv.org/pdf/2607.08952)). A stretch: no
    experiment varies the length of explanations of language questions,
    which is why the draw above measures it here.
  - Accuracy: GPT-4 explained 27 of its 33 right answers correctly (82 %)
    on 41 radiology exam questions
    ([preprint](https://medrxiv.org/content/10.1101/2023.09.06.23295144v1.full-text));
    course directors found GPT-4's rationales usable after review
    ([BMC Med Educ 2025](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC11877964/));
    about 7 % of GPT-4's exam feedback had errors
    ([Herklotz et al. 2025](https://arxiv.org/abs/2511.04213v1)). A
    stretch on subject, but it sets the expectation (5 to 20 % wrong) and
    keeps the teacher's approval. No study measured explanations of
    English exam questions; the satisfied share and the "wrong" reason
    measure it on our items.
- **The prompt** gives the key and asks the AI to explain it, never to
  change it; quotes the text's words or names the rule; one sentence on a
  likely trap; plain words for the level; about the question, never the
  student. The item is fenced with a random id like the student's text in
  4.2a.
- **A Longman CAE iTest CD (2007)** the owner has holds two old-format
  C1 Advanced tests as XML with keys and MP3s, no transcripts and no
  explanations. Its licence allows one computer and use with a class but
  forbids a derivative product, so it may be converted only for the
  school's own use and kept in the private content repository, never in
  this public one (`IDEAS.md`).

## Mixed tests (2026-12-24)

The owner's decision, after a pilot test for one class (in the private
content repository):

- A test may mix real Cambridge tasks with tasks Claude writes on the
  words and grammar the class learnt, in the same exam format. Claude
  writes where a task checks a word or a grammar form in a short context
  (A2 Key Reading Part 1, Parts 4 and 5); the longer reading texts
  (Parts 2 and 3) and the writing tasks (Parts 6 and 7) stay real
  Cambridge tasks at the students' level.
- Nothing goes out automatically: the teacher approves every test as now
  (draft → preview → published), and that approval is the check instead
  of the eval that was required first. A golden-set eval comes back when
  generation runs inside the app.
- The exam's README in the content repository marks which tasks and keys
  Claude wrote and which come from a book, with the page.

## The runner's layout (2026-12-25)

The owner's review of the A1 Movers, A2 Key and B1 Preliminary tests:

- No side navigator: a strip of part squares with short names ("L1",
  "RW3"), grouped under each paper's name, over and under the part, for
  every test. The short name comes from the part's title (paper and "Part
  N"), so the content needs no new field.
- A part built around one picture shows it beside the questions, held in
  view (owner's choice "A: the picture stays"); on a phone it stays at the
  top. Every exam picture opens full screen on a tap, not on a swipe, so
  scrolling stays free.
- "Rule icy" (owner's name): a pool option is struck through once per
  question that chose it, so a second use shows as a second line. A taken
  letter can be chosen again (the old view disabled it when each option
  fits once): the student sees the repeat instead of being stopped.
- Gaps in a text are answered both in the text and in the list under it
  (owner's choice "both"): the gap opens a chooser in place, the list
  stays for the keyboard and the screen reader, and both show one answer.
- A part that repeats its story for a second task is shown under the
  story on the same screen, found by the repeated paragraphs rather than a
  new field in the import format.
- A form's gap stays in its line when the prompt holds the gap (`___`,
  `...` or `…`); the import format already carries it in the prompt.
- "Saving…" shows only after a save takes 0.8 s: a slow typist saves after
  nearly every key, and the bar flickered between "Saved" and "Saving…"
  (owner, 2026-12-25).

## Backups (step 6.1, 2026-12-26)

Sub-step 6.1a: dumps, retention, the `restore` command and its test. 6.1b
(a mirror of the exam files, a daily restore check, a status API) and 6.1c
(Settings › Backups, a second copy folder) come later.

- **Owner's decisions (2026-12-26):** no off-site copy (no cloud, no
  GitHub): the dumps stay on the PC, a second folder such as a USB drive
  comes in 6.1c. Retention 24 hourly + 14 daily + 12 monthly. Restore from
  the command line only (an MCP tool later, together). After the exam
  server closes (after 2026-12-28) its database replaces the PC's and
  becomes the main one, so `restore` takes a dump of the droplet's
  `pg_dump -Fc` (Postgres 18.7 on Ubuntu) as it is. Defaults taken without
  asking: the PC backs up its own database; day and month buckets in the
  PC's local time; the sessions table's rows left out; gzip, `pg_dump`'s
  default.
- **`pg_dump` from the app, no backup tool.** pgBackRest does not run on
  Windows (a GSoC port shipped no build: PGConf.DE 2025 "Andras in
  Windowsland",
  <https://www.postgresql.eu/events/pgconfde2025/sessions/session/6563/slides/655/Andras_in_Windowsland.pdf>;
  pgsql-general:
  <https://postgresql.org/message-id/e9bf265b-641f-43bc-80cc-ce9d47ad24b5%40aklaver.com>),
  and its maintenance was in question in 2026
  (<https://www.percona.com/?p=44617>); WAL-G and Barman are Linux tools
  for WAL archiving on a server. A school's database is a few MB (the
  exam server's hourly dumps were about 0.5 MB), so a logical dump every
  hour is seconds of work and needs only the `pg_dump.exe` and
  `pg_restore.exe` the Postgres release the exe carries already has. A
  custom-format dump restores into another Postgres of the same or a newer
  major (<https://www.postgresql.org/docs/18/app-pgdump.html>).
- **What a dump holds is recorded in the same snapshot.** A
  repeatable-read transaction exports its snapshot
  (`pg_export_snapshot()`), counts every table's rows, reads the WAL
  position and the last migration, and `pg_dump --snapshot` dumps exactly
  that snapshot (<https://www.postgresql.org/docs/18/functions-admin.html#FUNCTIONS-SNAPSHOT-SYNCHRONIZATION>).
  The counts go into the dump's info file with its SHA-256; a restore
  compares them.
- **A dump only when the data changed:** every 5 minutes the loop checks
  the newest good dump's age by the wall clock (a PC that slept catches
  up) and whether `pg_current_wal_lsn()` moved since it. No scheduler
  crate.
- **Retention as restic's `forget`:** `--keep-hourly 24 --keep-daily 14
  --keep-monthly 12` keeps the newest snapshot of each of the last n
  hours, days or months *that have one*, so the result does not depend on
  when it runs and a gap (the PC off for a week) empties nothing
  (<https://restic.readthedocs.io/en/stable/060_forget.html>). Retention
  runs only after a dump that succeeded, deletes only files with our name
  pattern and never the newest dump.
- **The restore replaces nothing until the dump is checked:** it restores
  into `english_school_restoring` with `pg_restore --exit-on-error`
  (<https://www.postgresql.org/docs/18/app-pgrestore.html>), checks every
  applied migration is this app's with the same checksum and the row
  counts against the info file, then renames; the replaced database is
  kept, and a `before-restore` dump is made first. A backup counts once a
  restore of it was tested: the restore test and the exe smoke test
  restore dumps the app made itself, as restore-testing guidance asks
  (Manning, "PostgreSQL Mistakes and How to Avoid Them", ch. 9:
  <https://www.manning.com/preview/postgresql-mistakes-and-how-to-avoid-them/chapter-9>;
  SCaLE 21x, "Testing your PostgreSQL backups":
  <https://www.socallinuxexpo.org/sites/default/files/presentations/Testing%20your%20PostgreSQL%20backups%20a%20practical%20guide%20SCaLE%2021x%202024-03-15.pdf>).
  A daily restore check of the newest dump comes in 6.1b.
- **The exam files' id sequence moves past the files on disk** after a
  restore: files are stored as `<id>.<ext>` and an older dump's sequence
  would give a new upload the name of a file a later exam owns.
- **Dumps under `%LOCALAPPDATA%`, never Documents:** OneDrive's Known
  Folder Move syncs Documents, and a synced folder mirrors a damaged or
  half-written file to the cloud copy and back
  (<https://learn.microsoft.com/onedrive/redirect-known-folders>; a
  Microsoft Q&A case of Outlook files broken once Documents synced:
  <https://learn.microsoft.com/en-us/answers/questions/5839299/syncing-my-documents-folder-to-one-drive-changed-t>).
- **Crates: none new for Windows.** `sha2` 0.11 (sqlx's version) for the
  checksum, tokio's `process`, and `time` 0.3.55 (cookie's version) with
  `local-offset` for the local day and month: on Windows it calls the
  system directly, on Unix it adds `num_threads` 0.1.8 (by time's
  maintainer, MIT or Apache-2.0, 324 M downloads, 79 M in the last 90
  days, release 2026-10:
  <https://crates.io/crates/num_threads>). On Unix with several threads
  `time` cannot read the offset safely and says so
  (<https://docs.rs/time/0.3.55/time/struct.UtcOffset.html#method.local_offset_at>);
  the buckets fall back to UTC there, which only Linux CI meets.
- **The restore test starts two fresh embedded servers** (a source with
  data and an empty data folder to restore into), one after the other in
  one test. Under the gate's load (the other tests, e2e, builds) their
  `initdb` passed the 1-minute limit of one `initdb`/`pg_ctl` call twice in
  a row; the limit is now 3 minutes (`COMMAND_TIMEOUT` in `db.rs`). It
  only bounds a hang; the exe's first start on a slow PC gains from it too.
- **With `DATABASE_URL`**, backups are off unless `PG_BIN_DIR` points at
  the tools; their password then comes from libpq's own `PGPASSWORD` or
  pgpass file, since the URL's password is not readable back from sqlx's
  options.
- **The droplet's dump restores:** on 2026-12-26 the newest hourly dump of
  the exam server (migration 26) restored into an empty data folder: 37
  tables, every table's row count equal to the rows in the dump's COPY
  data; the next start dumped it (`before-migration-0027`) and applied 27
  and 28. Its sessions table came with its rows (the droplet dumped them);
  they are logins of browsers that never reach the PC.

## MCP server (planned, 2026-12-26)

The spec lives in `docs/MCP.md`, written with the owner tool by tool: the
protocol revision, the `rmcp` SDK with its quality check, the levels (read,
reversible write, drafts, never), the journal, the dangers and the build
order. Decisions move here as each PR builds them.

## Docs-only gate (2026-12-27)

- A change that touches only `*.md` files runs the docs gate (`mise run
  check-docs`: rumdl, typos, betterleaks, large files over 500 KB, agnix)
  instead of the full one (about 16 minutes in CI: Rust tests, e2e, the
  Windows exe). Owner, 2026-12-27. agnix is in it because `CLAUDE.md` and
  the skills are Markdown that agnix lints.
- `mise run check` stays the one command: `scripts/changed-scope.sh` lists
  the files changed against the merge base with `origin/main` (in CI: the
  pull request's base, or the commit before a push to `main`) and
  `scripts/check.sh` runs `check-docs` or `check-full`. Anything unclear
  means the full gate: no base, an unknown base, no changed file. A rename
  counts as a deletion plus an addition, so `x.rs` → `x.md` is full.
- Docs means `*.md` only. `web/openapi.json`, `.sqlx/`, `mise.toml`,
  `hk.pkl`, `_typos.toml`, `deny.toml`, `.betterleaks.toml`,
  `.claude/settings.json` and skill scripts are not docs, so any of them
  runs the full gate. No code embeds a `.md` file (no `include_str!` of
  one, checked 2026-12-27).
- No `paths-ignore` in the workflow: GitHub documents that a required check
  whose workflow is skipped by a path filter stays "Pending" and blocks the
  merge, with a docs-only change as its example
  (<https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/troubleshooting-required-status-checks>;
  the request to let such checks pass is still open:
  <https://github.com/orgs/community/discussions/44490>). Mergify's
  argument is the same: a path filter decides whether the workflow runs,
  not whether the change is safe
  (<https://mergify.com/blog/path-filters-are-not-a-ci-gate>). So both
  jobs (`check`, required, and `exe`) always run, pick the gate in their
  first step, and on a docs-only change skip the heavy steps and succeed.
- Changed files come from plain `git diff` over a full-history checkout,
  not a marketplace action: `tj-actions/changed-files` was compromised in
  March 2025 (CVE-2025-30066) and `dorny/paths-filter` warns that its file
  lists carry attacker-chosen names on pull requests; a dozen lines of git
  need neither (<https://github.com/dorny/paths-filter>,
  <https://dev.to/scienta/get-changed-files-in-github-actions-1p36>).
- In the docs path CI installs only the docs gate's tools and sets
  `MISE_TASK_RUN_AUTO_INSTALL=false`: otherwise `mise run` installs every
  missing tool of `mise.toml` first (the exe job's log shows it fetching
  rumdl, betterleaks and osv-scanner it never uses).

## Worktree cleanup (2027-01-02)

- A worktree is removed once its pull request is merged. On 2027-01-02 the
  PC held 14 worktrees of merged PRs, about 137 GB of `target/` between them
  (5 to 11 GB each), because nothing removed them.
- The trigger is an event, not a schedule: merged worktrees are removed
  before a new one is added, which is when the disk fills up. Once a week is
  the backstop. Rejected: a daily scheduled task, one more thing to maintain
  on the teacher's PC for the same result.
- Safe to remove means all of these: the PR is `MERGED`
  (`gh pr list --state merged --head <branch>`), `git status --porcelain` is
  empty, every commit is pushed, and no other session works there. GitHub's state decides, because a
  squash merge leaves the branch looking unmerged to git.
- `git worktree remove` without `--force` refuses a worktree with modified or
  untracked files (<https://git-scm.com/docs/git-worktree>). It does not look
  at ignored files: nothing worth keeping may live only there. The branch
  stays.
- Claude Code's own sweep is not enough: it removes worktrees that Claude
  created for subagents and background sessions, clean and pushed, only after
  `cleanupPeriodDays` (<https://code.claude.com/docs/en/worktrees>), 30 days
  by default. A week of parallel work fills the disk sooner.
- One shared `CARGO_TARGET_DIR` for all worktrees was not adopted: cargo locks
  the whole build directory, so parallel sessions would wait for each other's
  builds (<https://goals.rust-lang.org/2025h2/cargo-build-dir-layout.html>).

## Domain rules

- The old rule "correct answers never reach the client" is dropped for
  the lesson room; a test sat alone gets its exam without keys (step 3.2).
- Content goes draft → preview → published after a human approves it.
- Timer by mode: exam and mock exam yes; discussion lesson no; flashcards never.
- Every answer is an event with its response time; response time affects
  scheduling.

## Evidence behind the flashcard timer decision

- Chan et al. 2024 (J. Exp. Psychology: General, 6 experiments): a response
  deadline lowers accuracy during practice but does not change the testing
  benefit. <https://par.nsf.gov/servlets/purl/10511813>
- Jazbutis et al. 2023 (randomised, n = 211 adults): timed and untimed practice
  forgot equally; untimed transferred better; timing raised stress.
  <https://jnc.psychopen.eu/index.php/jnc/article/view/7721>
- Elgort 2011: response time and its variability show how automatic a word is,
  hence response time feeds scheduling.
  <https://www.lextutor.ca/freq/lists_download/elgort_2011.pdf>
- Fuchs et al. 2013: speeded practice helped young children automate facts
  they already knew; it is not about learning new items.
  <https://pmc.ncbi.nlm.nih.gov/articles/PMC3779611>
- No study found that tests foreign-language flashcards with and without a
  timer on long-term retention; our own response-time data can test it later.

## Flashcard grades from correctness and response time

FSRS takes a grade (Again, Hard, Good, Easy) for each review; the student does
not pick it, we derive it:

| Grade | When |
|---|---|
| Again | the answer is wrong |
| Hard | correct, but slower than 2 × the student's median for this card type |
| Good | correct, normal or fast |
| Easy | correct and faster than 0.7 × the median, and the previous review on a different day was fast and correct too |

- Repeats within one session (for example after Again) are recorded as events
  but get at most Good: Easy is earned only across days.
- Until a student has about 20 answers, time is ignored (Again or Good only).
- Answers slower than about 60 s count as distraction and are not used as a
  speed signal.
- Time since the last review is not part of the grade: FSRS already grows
  stability more after a longer gap.
- The factors (2, 0.7, 20, 60 s) live in configuration. They are our
  hypothesis: no study tested this mapping. Raw response times are kept, so
  mappings can later be compared on our data by prediction error.

Evidence:

- van Rijn, van Maanen & van Woudenberg 2009 (n = 74 pupils aged about 15,
  20 French-Dutch words, 15 min, test next day): the schedule that compared
  observed with expected latency beat plain flashcards (p = 0.032) and the
  non-adaptive model (p = 0.010); F(3,70) = 4.19. Close to our case; small
  sample, one session, the authors later sold the method (SlimStampen).
  <https://www.ai.rug.nl/~leendert/pubs/VanRijn-ICCM2009.pdf>
- Sense et al. 2016: a person's rate of forgetting estimated from accuracy and
  response time is stable over time but differs across materials, hence a
  personal median per card type instead of fixed seconds.
  <https://pubmed.ncbi.nlm.nih.gov/26748838/>
- Pyc & Rawson 2009: harder but correct retrievals lead to better final
  recall, hence a slow correct answer is Hard, not Again.
  <https://core.ac.uk/download/357306317.pdf>
- FSRS itself does not use response time; the open benchmark (about 10,000
  Anki collections, 350 million reviews) feeds it only to an LSTM model.
  <https://github.com/open-spaced-repetition/srs-benchmark>
- Duolingo half-life regression (Settles & Meeder 2016) models recall as
  2^(−Δ/h) of the days since last seen, without response time.
  <https://aclanthology.org/P16-1174>
