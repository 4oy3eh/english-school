# Compile times

Rust compile times, one row per step of the trial project
(`docs/TRIAL-PLAN.md`), so the cost of every step (sqlx, fsrs, utoipa and so
on) is visible.

## How to measure

```bash
STEP="0 skeleton" mise run compile-times
```

- `RUNS` (default 3): runs per measurement; the median is reported.
- `EDIT_FILE` (default `crates/server/src/lib.rs`): the file that gets a small
  new function before every incremental run. The script puts the original
  file back when it ends.
- The script prints the row for the table below to stdout and every single
  run to stderr. If the runs of one measurement differ a lot, note it next to
  the row: the median alone hides it.
- For a per-crate breakdown, `cargo build --timings` writes
  `target/cargo-timings/cargo-timing.html`.

## Columns

All values are seconds, median of `RUNS` runs.

| Column | What is measured |
|---|---|
| Clean debug | `cargo clean`, then `cargo build --workspace` |
| Clean release | `cargo clean`, then `cargo build --workspace --release` |
| Edit + build | one edit in `EDIT_FILE`, then `cargo build` on a warm cache |
| Edit + check | one edit, then `cargo check` on a warm cache |
| Edit + test build | one edit, then `cargo test --no-run` on a warm cache |
| Gate | the whole `mise run check` on a warm cache |

## Conditions

Every row is measured under the same conditions, otherwise rows cannot be
compared:

- the laptop is on AC power: on battery a first attempt gave 12 to 47 s for
  the same clean build;
- the OLED idle screen saver (MyASUS `AsusOLEDShifter`) may start while the
  machine is idle: it ignores the Windows keep-awake request. It ran during
  part of the step 0 and 1 runs; the medians agree with extra gate runs made
  outside the benchmark, so the rows stand. Check the spread of each row;
  a large spread means re-measure;
- no other heavy load on the machine; rust-analyzer is idle.

Machine: Intel Core i5-12500H (16 threads), 32 GB RAM, Windows 11,
rustc 1.100.1, Microsoft Defender real-time protection on. A Dev Drive (where
Defender scans less) is an experiment for step 7.

## Results

Measured on 2026-12-18 on AC power, step 1 right after step 0.

| Step | Clean debug | Clean release | Edit + build | Edit + check | Edit + test build | Gate |
|---|---|---|---|---|---|---|
| 0 skeleton | 12.8 | 18.7 | 1.3 | 0.3 | 0.8 | 4.2 |
| 1 postgres + sqlx | 53.7 | 117.4 | 3.8 | 0.9 | 5.9 | 118.8 |

- Step 0: the runs of one measurement differ by less than 2 s.
- Step 1: clean release 105.6 to 123.5 s, gate 95.5 to 122.8 s. Most of the
  gate is a rebuild, not tests: every run recompiles sqlx, rustls, ring and
  `server`, because `db-prepare-check` (`cargo sqlx prepare --check`) and
  `rust-test` invalidate each other's build artifacts and wait on the same
  build directory lock. Cause and fix are for step 7.
