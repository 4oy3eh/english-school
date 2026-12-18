# Changelog

All notable changes to this project. Format: `## YYYY-MM-DD — summary`,
followed by bullet points.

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
