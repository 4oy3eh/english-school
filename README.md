# English School

A platform for a language school: exams, live lessons, homework, flashcards with
spaced repetition and per-student analytics.

Status: project skeleton. The quality gate and the toolchain are in place; the
features are planned in [docs/DECISIONS.md](docs/DECISIONS.md).

## Layout

| Path | What it is |
|---|---|
| `crates/server/` | HTTP server (Rust, Axum) and database access (sqlx, Postgres) |
| `crates/dev-db/` | Dev tool: runs a command against a throwaway migrated Postgres |
| `web/` | Web app (React, TypeScript, Vite) |
| `docs/` | Decisions, roadmap and their sources |

## Getting started

Needs [mise](https://mise.jdx.dev). On Windows also the Visual Studio Build
Tools with the C++ workload (the Rust linker).

```bash
mise install          # Rust, Node, pnpm and every checker, pinned
mise run setup        # frontend dependencies
hk install --mise     # git hooks
mise run check        # the full quality gate
```

Run it:

```bash
cargo run -p server   # http://127.0.0.1:8080/health (starts an embedded Postgres)
cd web && pnpm dev    # http://localhost:5173
```

The one exe for a teacher's Windows PC (Postgres and the web app inside,
data in `%LOCALAPPDATA%\EnglishSchool`, opens the browser):

```bash
mise run exe              # dist/english-school.exe
mise run exe-smoke-test   # start it on empty data, crash it, start again
```

## Quality gate

`mise run check` runs rustfmt, clippy (warnings are errors), tests, cargo-deny,
cargo-machete, oxlint, oxfmt, tsc, knip, a production build, betterleaks,
OSV-Scanner, typos, rumdl, jactionlint and agnix, and checks that the sqlx
offline data (`.sqlx/`) matches the queries. CI runs the same command.

## Licence

The source is public to read, but no licence is granted: all rights reserved.
See `docs/DECISIONS.md`.
