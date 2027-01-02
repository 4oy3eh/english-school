# English School — Project Context

A platform for a language school: exams, live lessons, homework, flashcards with
spaced repetition, and per-student analytics, for one school. A research project
on bringing AI into a school's daily work, and a portfolio: it is not for sale.
The previous Python version lives in
`../EnglishSchoolLiza` (reference only, not a dependency).

Decisions, roadmap and their sources: `docs/DECISIONS.md`. Read it before
proposing anything that touches scope or stack.

## Stack

- Backend: Rust (edition 2024), Axum, Tokio. Cargo workspace under `crates/`.
- Frontend: React + TypeScript (strict), Vite, in `web/`.
- Database: PostgreSQL via sqlx; one database engine everywhere. Embedded
  Postgres (`postgresql_embedded`) unless `DATABASE_URL` is set.
- Runs on the teacher's PC, which is the server; no always-on server is planned
  yet.

## Commands

```bash
mise install            # tools pinned in mise.toml
mise run setup          # frontend dependencies (web/)
mise run web-e2e-setup  # browser of the end-to-end tests (once; the gate needs it)
hk install --mise       # git hooks (hk.pkl)
mise run check          # THE quality gate — must pass before every commit and PR
mise run check-full     # the full gate, whatever changed
mise run fix            # safe autofixes (rustfmt, clippy --fix, oxfmt, oxlint, typos, rumdl)
cargo run -p server     # backend on 127.0.0.1:8080 (SERVER_ADDR to change), embedded Postgres
mise run db-prepare     # after changing a query or migration: regenerate .sqlx/ and commit it
cd web && pnpm dev      # frontend dev server
mise run exe            # dist/english-school.exe (feature `bundle`), Windows
mise run exe-smoke-test # start the exe on empty data, crash it, start again
```

In Claude's Bash on Windows, put the mise tools on PATH first, because the hk
hooks call bare `mise`: `export PATH="$(mise bin-paths | tr '\n' ':')$PATH"`.

If `cargo deny` fails with "failed to reset advisory-db", an aborted gate run
left `~/.cargo/advisory-dbs/*/.git/index.lock` behind (mise stops sibling tasks
when one fails). Delete that lock file when no git process is running.

## Quality gates

- Source of the approach: <https://github.com/mokevnin/dev-quality-gates>
  (`docs/adopt.md`). A new check is proven to fail once before it is trusted.
- `mise run check` must pass before every commit and every PR; CI runs the same
  command. Tool versions are pinned in `mise.toml`.
- `mise run check` picks the gate by the change against `origin/main` (CI: the
  pull request's base): only `*.md` files run `check-docs` (rumdl, typos,
  betterleaks, large files, agnix), anything else runs `check-full`. Generated
  and config files (`web/openapi.json`, `.sqlx/`, `mise.toml`, ...) are not
  docs. Never `paths-ignore` a required check: skipped, it stays pending and
  blocks the merge (`docs/DECISIONS.md`, "Docs-only gate").
- Linter rules are never disabled to get green: no `#[allow(...)]` or
  `oxlint-disable` without the rule name and a reason comment, no rule dropped
  from `Cargo.toml`, `clippy.toml` or the oxlint config to pass.
- Every exception in `deny.toml`, `.betterleaks.toml` or `_typos.toml` carries
  its reason. A real secret is rotated, never allowlisted.
- Generated files are never edited by hand: change the generator, regenerate.

## Research rules (MANDATORY)

- Before recommending a stack, library, tool or practice: search the web for how
  it is done now (current year, popular, maintained) and cite sources. Do not
  answer from model memory.
- Before adopting open source: check its quality (recent activity, contributor
  spread, downloads, licence). If it is weak, we build it ourselves.
- For learning-effect questions (timers, repetition, feedback, any pedagogical
  "experiment"): find scientific papers (meta-analyses first), report results
  with numbers, and give a separate verdict on whether they really transfer to
  our case or are a stretch.

## Domain rules (NEVER violate)

1. **Content is published only after a human approved it**: draft → preview →
   published. This includes AI-generated tasks. The preview renders the same
   components the student sees, plus answers and explanations.
2. **The timer depends on the mode.** Exam: server-authoritative timer. Lesson
   running a mock exam: same as an exam. Lesson as a discussion: no timer.
   Flashcards: never a timer.
3. **Every student answer is recorded as an event**: who, which item or word,
   correct or not, response time, in which mode. Analytics and spaced
   repetition are built on these events; response time affects scheduling (a
   correct but slow answer brings the word back sooner).
4. **Every LLM call logs** model id, token usage and latency. Model names come
   from configuration, never hardcoded in logic.

## UI work

Read `docs/DESIGN.md` before building or changing any screen: who uses it,
the two themes, tokens, language and banned defaults.

## Code style

- Rust: doc comments on every public item (`missing_docs`), no `unwrap`/`expect`
  outside tests, no `unsafe` (all enforced by clippy and rustc lints).
- TypeScript: `strict` plus `noUncheckedIndexedAccess`; oxlint and oxfmt.
- Functions at most 50 lines (clippy `too_many_lines`). Meaningful names.
- Comments and docs in English.

## Licences

The code is public but all rights reserved, and the exe goes to the school's
PCs: copyleft in what we link would put the exe under that licence. So only
permissive licences in linked dependencies (MIT, Apache-2.0, BSD, ISC, Zlib,
Unicode). `cargo deny` enforces it for Rust; check npm packages by hand until a
gate covers them.

## Private content

This repository holds only the app. Every exam and test, whatever its licence
(Cambridge and other publishers, our own, AI-generated, IQ tests), with its
recordings and pictures, raw sources and student history, lives in the private
repository
[`4oy3eh/english-school-content`](https://github.com/4oy3eh/english-school-content),
cloned next to this one as `../english-school-content` on every computer
(`.claude/settings.json` gives Claude access to it). Its README describes the
layout. Nothing from it is ever committed here, quoted in a public PR or sent
to an outside service. The automated tests keep using the made-up exam in this
repository: CI cannot read the private one.

## Git workflow

- `main` is protected by the gate; every change is a branch + **draft** PR.
- Conventional commits: `type(scope): summary` (`feat`, `fix`, `test`, `docs`,
  `chore`, `refactor`, `ci`). One tool or one topic per commit.
- A worktree goes once its PR is merged: each keeps about 10 GB of `target/`.
  Before adding a worktree, and at least once a week, go through
  `git worktree list` and run `git worktree remove <path>` for every merged
  one. Never `--force`: if git refuses, or the PR is open or missing, keep the
  worktree and tell the owner (`docs/DECISIONS.md`, "Worktree cleanup").

## Agent workflow

- The main chat is the orchestrator: it plans, makes decisions with the owner
  and reviews results. Small self-contained tasks (a file edit, a search, a gate
  run, packaging a PR) go to subagents.
- One PR per session: after a PR is opened the owner runs `/clear`, so the next
  session starts from the repo alone. State that matters lives in the repo: the
  plan status in `docs/PLAN.md`, open PRs, `docs/DECISIONS.md`.

## Documentation

- Every folder with code has a `README.md`: its purpose and its main types.
- `CHANGELOG.md` at the root gets an entry for every meaningful change.
