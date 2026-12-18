# Changelog

All notable changes to this project. Format: `## YYYY-MM-DD — summary`,
followed by bullet points.

## 2026-12-18 — compile-time baseline (trial step 0)

- `scripts/compile-times.sh` (`mise run compile-times`): clean debug and
  release builds, rebuilds after one source edit and the whole gate, median
  of three runs, one row for `docs/compile-times.md`. A failing build stops
  the script instead of being timed.
- `docs/compile-times.md`: method, conditions and the rows of steps 0 and 1.
  The gate grew from 4 s to about 2 min with sqlx, mostly from rebuilds
  between `db-prepare-check` and `rust-test`.

## 2026-12-18 — typos hook step works on Windows

- `hk.pkl`: the `typos` step runs in `sh` (hk's `shell` setting). Its check is
  a POSIX script that cmd.exe could not run, so on Windows the hook skipped the
  check and silently rewrote typos instead of reporting them.

## 2026-12-18 — Postgres and sqlx (trial step 1)

- `server`: sqlx 0.9 on PostgreSQL; an embedded Postgres 18 with persistent
  data in `.data/` unless `DATABASE_URL` is set; a server left running by a
  killed process is stopped at start.
- Migrations in `crates/server/migrations/`, embedded with `sqlx::migrate!`
  and applied at start-up; a baseline migration for now.
- `/health` queries the database and answers `503` when it cannot.
- Integration test on a throwaway embedded Postgres.
- `dev-db` tool, `mise run db-prepare` and the new gate check
  `db-prepare-check` (`cargo sqlx prepare --check`); `.sqlx/` committed,
  `SQLX_OFFLINE=true`; sqlx-cli pinned in `mise.toml`.
- `deny.toml`: per-crate exceptions for the PostgreSQL Licence and
  CDLA-Permissive-2.0, with reasons.

## 2026-12-18 — agent workflow and plan status

- `CLAUDE.md`: the main chat orchestrates and delegates small tasks to
  subagents; one PR per session, state kept in the repo.
- `docs/TRIAL-PLAN.md`: status table of the trial steps.
- `.gitignore`: git worktrees of Claude subagents (`.claude/worktrees/`).

## 2026-12-18 — trial project plan and decisions

- `docs/TRIAL-PLAN.md`: the trial project in eight steps.
- `docs/DECISIONS.md`: no licence (all rights reserved), `main` protected on
  GitHub, embedded Postgres by default, flashcard grades from correctness and
  response time with their evidence.

## 2026-12-18 — project skeleton and quality gate

- Rust workspace with the `server` crate (Axum, `/health`) and its test.
- React + TypeScript web app (Vite), strict type checking.
- Toolchain pinned in `mise.toml`; `mise run check` as the single gate; hk git
  hooks; CI and a weekly vulnerability scan on GitHub Actions; Renovate.
- `CLAUDE.md`, decisions and roadmap in `docs/DECISIONS.md`.
