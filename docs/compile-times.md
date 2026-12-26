# Compile times

One number per step (`docs/PLAN.md`; the trial project before it): **edit +
build**, the rebuild after one small source edit on a warm cache. It is the
wait in every edit → build → test loop, the agent's and a developer's.

## Why only this number

- The Rust compiler performance survey 2025 found incremental rebuilds after
  a small edit to be the main pain of Rust developers; rebuild time depends
  a lot on the size of the project, less on the number of dependencies.
  The Rust project's 2026 "Fast Builds" goals target exactly this case.
- Clean builds and the CI time matter for a fresh checkout and for CI, not
  for the daily loop; they are looked at only when they hurt. On this
  laptop they were also too noisy to compare (see step 3 below).
- Target: **at most about 10 s**. Above it, run `cargo build --timings`
  (per-crate HTML report in `target/cargo-timings/`) to find the cause, then
  fix it: less debug info or another linker (Cargo guide "Optimizing Build
  Performance"), or split the slow crate.

## How to measure

After each step, on AC power:

```bash
STEP="4 flashcards" mise run compile-times
```

- The script appends a small function to `EDIT_FILE` (default
  `crates/server/src/lib.rs`), runs `cargo build --workspace` and repeats
  `RUNS` times (default 3); it puts the file back when it ends.
- It prints the row for the table below to stdout and every run to stderr.
  If the runs differ by more than a second, note it next to the row.
- The ASUS OLED idle screen saver (`AsusOLEDShifter`) starts when nobody uses
  the machine and halves its speed; a run it hits stands out in the spread.

Machine: Intel Core i5-12500H (16 threads), 32 GB RAM, Windows 11,
rustc 1.100.1, Microsoft Defender real-time protection on. Until
2026-12-23 an old setting excluded the whole `C:` drive from Defender, so
every row up to step 3.3d was measured without it scanning the build's
files; rows from "build speed" on are measured with it.

## Results

Seconds, median of three runs.

| Step | Edit + build |
|---|---|
| 0 skeleton | 1.3 |
| 1 postgres + sqlx | 3.8 |
| 2 login | 6.3 |
| 3 openapi + orval | 5.6 |
| 4 flashcards + fsrs | 3.5 |
| 5a cambridge exams | 4.1 |
| 5b lesson room | 4.3 |
| 6 one exe | 6.2 |
| 1.1 design system | 8.4 |
| 1.2 app shell | 4.2 |
| 1.3 card entry | 6.9 |
| 2.1a item types | 5.0 |
| 2.1b drawing canvas | 4.6 |
| 2.3a exam bank | 6.8 |
| 2.3b exam import | 4.7 |
| 2.4a exam versions | 19.6 ⚠ |
| 3.1a students and groups | 9.1 |
| 3.1b tests and joining | 8.6 |
| 3.1c classroom network | 8.3 |
| 3.2a attempt time and answers | 12.8 ⚠ |
| 3.2b runner screen | 9.8 |
| 3.2c listening | 15.4 ⚠ |
| 3.3a grading rules | 6.0 |
| 3.3b grading job | 7.4 |
| 3.3c results | 9.2 |
| 3.3c2 answer to the key | 19.0 ⚠ |
| 3.3d report and scale | 21.6 ⚠ |
| build speed: less debug info | 10.9 ⚠ |
| 3.4a integrity events | 7.8 |
| 3.4b integrity rules | 9.4 |
| 4.2a writing by AI | 5.7 |
| 4.2b feedback by skill | 11.7 ⚠ |
| 3.5a answer revisions | 38.5 ⚠ |
| 3.5b moves, opens, device | 22.6 ⚠ |
| 3.5c paragraphs on screen | 20.4 ⚠ |
| 6.1a backups | 14.0 ⚠ |
| AI provider without its key | 55.7 ⚠ |

- Step 2: probably the router behind the generic session and login layers,
  which `server` compiles on every edit.
- Step 3: utoipa adds macros to the edited crate but no measurable rebuild
  time; the three runs were within 0.2 s.
- Step 4: `fsrs` 7 no longer pulls the burn ML framework (its dependencies
  are ndarray, rayon, wide, rand), so the feared cost did not appear. The
  drop from 5.6 s is the machine, not the code: the server crate only grew.
  Runs 3.4, 3.5, 3.5 s.
- Step 5a: `tower-http` (its `fs` part) and a new module in `server`;
  runs 4.1, 4.1, 4.3 s.
- Step 5b: axum's `ws` feature (tokio-tungstenite) and the lessons module;
  runs 4.3, 4.5, 4.3 s.
- Step 6: runs 6.6, 6.3, 6.2 s and again 6.8, 6.2, 6.2 s. Not the step:
  `main` (step 5b) measured the same hour in a worktree took 7.3, 6.9,
  6.8 s, so the machine was slower that day. Only `server` rebuilds after
  the edit; the exe's crates (`bundle` feature) are not built by it.
- Step 1.3: runs 7.0, 6.8, 6.9 s, under the 10 s line. The step adds one
  module of four handlers to `server` (`flashcards/deck_cards.rs`) and no
  dependency.
- Step 2.1a: runs 4.9, 5.0, 5.3 s. Two modules in `server`
  (`exams/item.rs`, `exams/drawing.rs`), no dependency.
- Step 2.1b: runs 4.6, 4.8, 4.5 s. Frontend only; the Rust code did not
  change.
- Step 2.3a: runs 6.9, 6.8, 6.7 s, under the 10 s line. Two small
  modules in `server` (`exams/papers.rs`, `exams/manage.rs`) and no
  dependency; the rise from 4.6 s is within what the machine varies day
  to day (step 6, 1.3).
- Step 2.3b: runs 4.7, 4.7, 4.8 s. Two modules in `server`
  (`exams/upload.rs`, `exams/export.rs`) and three dependencies: axum's
  `multipart` (multer), `zip` without its compression features, and
  `tempfile`.
- Step 2.4a: runs 19.1, 19.6, 20.7 s, but the machine was slow that day:
  `main` measured in a worktree right before and after gave 16.1 s (it
  gave 4.7 s the day before). Against that, the step adds about 23 %,
  which is about 5.8 s at the normal speed, under the 10 s line.
  `cargo build --timings` shows no single cause: the `server` lib went
  from 6.1 to 8.4 s and the `server` binary, rebuilt after any change in
  the lib, from 8.2 to 9.7 s, in step with about 1000 new lines (two
  modules, `exams/versions.rs` and `exams/edit.rs`) and no dependency.
- Step 3.1a: runs 9.2, 8.8, 9.1 s, under the 10 s line. A module of two
  files in `server` (`students/`) and `throttle.rs`, no dependency. `main`
  was not measured the same hour, so how much of the rise from about 6 s
  is the step and how much the machine is not known.
- Step 3.1b: runs 8.7, 8.6, 7.7 s, under the 10 s line. A module of
  four files in `server` (`assignments/`), no dependency. With
  `CARGO_BUILD_JOBS=4` (how the gate is run on this machine) the same
  edit took 25.0, 21.6, 20.7 s: rows are measured with cargo's default
  jobs.
- Step 3.1c: runs 9.6, 8.3, 8.2 s, under the 10 s line. A module of two
  files in `server` (`network/`) and two small dependencies, `if-addrs`
  and `qrcode` (only its SVG renderer), neither rebuilt on an edit.
- Step 3.2a: runs 18.8, 15.1, 16.1 s, then 14.3, 12.8, 12.6 s, but the
  machine was slow that day: `main` measured in a worktree the same hour
  gave 12.8, 10.9, 14.3 s, the same median. The step adds no measurable
  time: a module of five files in `server` (`attempts/`), no dependency.
- Step 3.2b: no Rust changed (the runner screen is all in `web/`). Runs
  13.6 and 9.8 s on the branch, 11.5 s on `main` in a worktree between
  them: the spread is the machine's.
- Step 3.2c: runs 26.5, 16.1, 14.6 s, then 23.1, 15.3, 15.4 s; `main`
  in a worktree between them gave 14.4, 13.2, 12.9 s. About 2 s of the
  rise is the step's: two files in `server` (`attempts/listening.rs`, the
  pure rules, and `attempts/tracks.rs`, a route with its `utoipa` and
  `sqlx` macros), no dependency. The rest is the machine, slower this
  evening than for 3.2b. If edits keep growing past 15 s on `main`, look
  at splitting `server` (the attempts and exams modules) into crates.
- Step 3.3a: runs 7.7, 6.0, 6.0 s. A module of pure functions in
  `server` (`grading/`, no macros), no dependency; under 10 s, so `main`
  was not measured.
- Step 3.3b: runs 9.2, 7.4, 7.3 s. A module in `server` (`results/`, nine
  `sqlx` queries), tokio's `time` feature, no new crate; under 10 s, so
  `main` was not measured.
- Step 3.3c: runs 11.6, 9.2, 9.1 s (the first run is the slow one, as
  before). Four files in `results/` (`table.rs`, `work.rs`, `change.rs`,
  `csv.rs`: five routes with their `utoipa` and `sqlx` macros), no
  dependency; under 10 s, so `main` was not measured.
- Step 3.3c2: runs 20.9, 17.5, 19.0 s, then 19.6, 21.3, 17.5 s; `main` in
  a worktree between them gave 24.0, 15.0, 16.9 s. The machine was slow
  this afternoon (`main` was 9.2 s at 3.3c the same morning); about 2 s
  may be the step's: one file in `server` (`results/to_key.rs`, a route
  with seven `sqlx` queries), no dependency.
- Step 3.3d: runs 25.2, 20.6, 22.1 s, then 22.7, 20.8, 21.6 s with
  cargo's default jobs; `main` in a worktree between them gave 21.7,
  20.4, 23.9 s. The step adds no measurable time: one module in `server`
  (`results/scale.rs`, pure functions, six types with `serde` and `utoipa`
  derives, no `sqlx` query) and two fields more on `Work`; no dependency.
  A first measurement with `CARGO_BUILD_JOBS=4` gave 23.9 s against 18.4
  and 19.0 s on `main`; on 2026-12-22 the two job counts gave almost the
  same time, unlike at step 3.1b. Not explained: the same edit on `main`
  took 9.2 s at step 3.3c and about 21 s now, and steps 3.3c2 and 3.3d
  add too little Rust for that. The next step is `cargo build --timings`.
  Whether the 3.3c2 row was measured with 4 jobs or the default was not
  written down.
- Build speed (2026-12-23): runs 11.8, 10.7, 10.8 s, then 11.6, 10.9,
  10.8 s; `main` in a worktree between them gave 16.6, 13.1, 13.2 s, so
  about 18 % less. `cargo build --timings` after the edit rebuilt only
  `server`: the lib 10.1 s and the binary 4.7 s, which relinks after any
  change in the lib. `cargo check` of the same edit took 3.7 s (macros,
  type checking), so most of the time was code generation and linking,
  and the binary's `.pdb` was 234 MB. The change: `debug =
  "line-tables-only"` for our crates and no debug info for dependencies
  (Cargo guide, "Optimizing Build Performance"); the `.pdb` is now 58 MB,
  the lib 5.5 s and the binary 4.0 s (the figures before were taken with
  the `C:` exclusion still in place, these with Defender scanning). Measured and not taken: the
  `rust-lld` linker (`linker = "rust-lld.exe"`, not yet the default on
  Windows), 11.2 s against 10.5 s in alternating blocks, inside the
  spread. `-Z time-passes` (with `RUSTC_BOOTSTRAP=1`) on what is left:
  the lib spends 1.3 s expanding macros (`sqlx`, `utoipa` and `serde`
  are proc macros, expanded again on every edit), 1.0 s writing
  metadata, about 2 s generating code and 1.2 s writing the `.rlib` and
  the incremental cache; the binary 2.0 s in the linker and 1.1 s in
  code generation. The same edit with the old settings and Defender off
  (the `C:` exclusion above) took 12.7 s against 7.6 s with less debug
  info, so Defender scanning the build's files may cost 3 to 4 s:
  measure it with `target/` excluded before deciding. Splitting
  `server` into crates would save part of the lib's time, not the
  binary's.
- Step 3.4a: runs 8.2, 7.2, 7.8 s with cargo's default jobs, under 10 s,
  so `main` was not measured. A new module in `server` (`integrity/`:
  two routes with `utoipa` and `sqlx` macros, pure checks), no
  dependency. On a clean PC in the morning of 2026-12-23 `main` took
  about 8 s and the build-speed branch about 5 s (not a table row); the
  10.9 s row above was measured under load at night.
- Step 3.4b: runs 9.9, 9.4, 9.2 s, under 10 s, so `main` was not
  measured. Two pure modules (`rules`, `presence`) and one route; the
  results table now reads the integrity events too. No dependency.
- Step 4.2b: runs 11.7, 11.7, 11.4 s, over the 10 s line, but the
  machine was slow that hour: `main` measured in a worktree right after
  gave 15.0, 11.5, 11.6 s, the same median. The step adds no measurable
  time: two modules in `server` (`results/feedback.rs`,
  `results/feedback_prompt.rs`), no dependency.
- Step 3.5a: runs 38.5, 32.0, 45.6 s, then 52.2, 36.2, 103.5 s; `main`
  measured in the same worktree between them gave 59.4, 41.7, 76.7 s. The
  machine was saturated (CPU at 100 %, other agents running their gates
  and dozens of Postgres processes at once), so the row is not comparable
  with the others; against `main` the step adds no measurable time. Two
  small modules in `server` (`attempts/splice.rs`, pure; `attempts/answers.rs`,
  five `sqlx` queries in place of one), no dependency. Measure again on a
  quiet machine before reading anything into it.
- Step 3.5b: runs 30.4, 19.8, 22.6 s, measured while other agents built
  and tested other branches on the same PC (more than 50 Postgres
  processes running), so the number is the machine's, not the step's;
  `main` was not measured for the same reason. The step adds no module
  and no dependency: it grows `integrity/` (`events.rs`, `ingest.rs`,
  `read.rs`) by a few functions and queries.
- Step 3.5c: runs 19.4, 35.8, 20.4 s, measured right after the gate on a
  PC where another agent was working on another branch, so again the
  machine's number more than the step's. The step adds no module and no
  dependency to `server`: two columns and a kind in `integrity/`.
- Step 6.1a: runs 14.0, 12.6, 19.1 s, right after this branch's gate,
  with another agent's branch building on the same PC; over the line, but
  like 3.5a and 3.5b the number is mostly the machine's. The step adds a
  module of five files in `server` (`backup/`, a few `sqlx` queries) and
  two direct dependencies the tree already built (`sha2`, `time` with
  `local-offset`, which on Windows compiles no new crate).
- AI provider without its key: runs 152.1, 55.7, 25.3 s, not a
  measurement of the step: another agent's build and browser tests ran
  on the same machine at the time (CPU at 100 %). The step adds about 60
  lines to `server/src/ai/` and no dependency; to be measured again on a
  quiet machine.
- The measurements run cargo with `--config` overrides; the linker is
  not part of cargo's artifact hash, so alternating `rust-lld` with
  `link.exe` in one `target/` rebuilds every build script each time.
  Compare linkers in blocks, with one unmeasured build first.

## Earlier full measurements (steps 0 to 3)

Until step 3 every row also had clean builds, other incremental builds and
the gate (seconds, medians):

| Step | Clean debug | Clean release | Edit + check | Edit + test build | Gate |
|---|---|---|---|---|---|
| 0 skeleton | 12.8 | 18.7 | 0.3 | 0.8 | 4.2 |
| 1 postgres + sqlx | 53.7 | 117.4 | 0.9 | 5.9 | 118.8 |
| 2 login | 54.8 | 118.9 | 1.6 | 7.1 | 139.8 |
| 3 openapi + orval | 83.1 ⚠ | 118.2 ⚠ | 1.6 | 7.8 | 116.8 |

- ⚠ Step 3: the machine was slow as a whole while nobody used it (one clean
  debug build took 165 s, `windows-sys` alone 38 s); these clean builds are
  not comparable. `cargo build --timings` showed `utoipa-gen` and `utoipa`
  off the critical path of a clean build.
- Most of the gate is a rebuild: `db-prepare-check`, `rust-test` and, since
  step 3, `api-codegen-check` (which builds and runs the `server` binary)
  invalidate each other's build artifacts. Worth fixing if the gate starts
  to hurt.
