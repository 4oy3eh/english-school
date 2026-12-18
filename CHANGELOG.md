# Changelog

All notable changes to this project. Format: `## YYYY-MM-DD — summary`,
followed by bullet points.

## 2026-12-18 — project skeleton and quality gate

- Rust workspace with the `server` crate (Axum, `/health`) and its test.
- React + TypeScript web app (Vite), strict type checking.
- Toolchain pinned in `mise.toml`; `mise run check` as the single gate; hk git
  hooks; CI and a weekly vulnerability scan on GitHub Actions; Renovate.
- `CLAUDE.md`, decisions and roadmap in `docs/DECISIONS.md`.
