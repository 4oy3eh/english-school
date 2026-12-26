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
mise run exe-smoke-test   # start it on empty data, crash it, restore its backup, start again
```

## Backups and restore

The app dumps its database every hour while the data changes, and before
every migration, into `backups` in its data folder
(`%LOCALAPPDATA%\EnglishSchool\backups` for the exe, never a OneDrive
folder). It keeps the newest dump of each of the last 24 hours, 14 days
and 12 months (hours, days and months without a dump do not count), the last
5 dumps before a migration and the last 3 before a restore. Each dump
`english_school-<UTC time>-<kind>.dump` has an info file `.json` with its
checksum and the rows of every table.

To go back to a dump, close the app, then:

```bash
english-school.exe backups                   # the dumps, oldest first
english-school.exe restore <file.dump>       # cargo run -p server -- restore <file.dump>
```

`restore` checks the dump (its checksum when it has an info file; a dump
from another server, such as the exam server's `pg_dump -Fc`, has none),
refuses one made by a newer app, dumps the current database first, restores
into a database of its own and checks it, and only then puts it in place;
the replaced database is kept as `english_school_replaced_<time>`. The next
start applies the migrations the dump does not have. A manual emergency
restore is in `crates/server/src/backup/README.md`.

## Quality gate

`mise run check` runs rustfmt, clippy (warnings are errors), tests, cargo-deny,
cargo-machete, oxlint, oxfmt, tsc, knip, a production build, betterleaks,
OSV-Scanner, typos, rumdl, jactionlint and agnix, and checks that the sqlx
offline data (`.sqlx/`) matches the queries. CI runs the same command.

## Licence

The source is public to read, but no licence is granted: all rights reserved.
See `docs/DECISIONS.md`.
