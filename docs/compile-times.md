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
- the OLED idle screen saver is not running;
- no other heavy load on the machine; rust-analyzer is idle.

Machine: Intel Core i5-12500H (16 threads), 32 GB RAM, Windows 11,
rustc 1.100.1, Microsoft Defender real-time protection on. A Dev Drive (where
Defender scans less) is an experiment for step 7.

## Results

Measured on 2026-12-18 on AC power. Runs of one measurement differ by less
than 2 s.

| Step | Clean debug | Clean release | Edit + build | Edit + check | Edit + test build | Gate |
|---|---|---|---|---|---|---|
| 0 skeleton | 12.8 | 18.7 | 1.3 | 0.3 | 0.8 | 4.2 |
