# The Claude Code harness

What is set up around Claude Code in this project, and how much each part
actually helps Claude. The details live in the files linked below; this page
is the map.

## What really helps Claude

1. **[CLAUDE.md](../CLAUDE.md) and the docs ([DECISIONS.md](DECISIONS.md),
   [DESIGN.md](DESIGN.md), [PLAN.md](PLAN.md)).** Every session starts from
   zero. Without them Claude would not know the stack, the decisions or where
   the work stopped, and would propose what was already rejected.
2. **The format hook after every edit
   ([.claude/hooks/post_edit.mjs](../.claude/hooks/post_edit.mjs)).** rustfmt
   or oxfmt runs on the file Claude just changed, so no steps are spent on
   formatting and the gate does not fail on whitespace.
3. **Strict linters and types (clippy with every warning an error, TypeScript
   `strict`).** The most useful part: Claude gets an exact message with what
   is wrong and where, and fixes it itself instead of the bug reaching the
   owner.
4. **Tests on a real Postgres and end-to-end tests in a browser.** Claude can
   prove a feature works, not only that it compiles.
5. **One command, `mise run check`.** No guessing what to run: one command,
   one answer, ready or not.
6. **One set of tool versions ([mise.toml](../mise.toml)).** Claude runs the
   same versions as CI, so "passes here, fails in CI" does not happen.
7. **MCP servers ([.mcp.json](../.mcp.json)).** `school` gives direct access to
   the app's tests and students; Playwright lets Claude open a screen and look
   at it; shadcn gives ready components instead of invented ones.
8. **Project skills ([.claude/skills/](../.claude/skills/)).** Step-by-step
   instructions for repeated tasks (reports, integrity review, UI review,
   research), so they need not be explained again.
9. **agnix (`mise run agent-config`).** Checks that CLAUDE.md, skills and hooks
   are valid; otherwise Claude would silently work without part of its
   instructions.
10. **Memory.** The owner's preferences survive `/clear` (local to the owner's
    PC, not in this repository).

## What helps little: protection for the owner, not help for Claude

11. **Git hooks ([hk.pkl](../hk.pkl)) and CI
    ([.github/workflows/check.yml](../.github/workflows/check.yml)).** They
    catch what Claude should already have caught with `check`. A safety net.
12. **Secret scan (betterleaks), osv-scanner, `cargo deny`, Renovate.** They
    protect the project (leaks, vulnerabilities, licences, updates) but do not
    make Claude faster.

## Rules Claude follows

13. **Research before advice.** Before recommending a stack, library, tool or
    practice, search the web for how it is done now and cite sources; never
    answer from model memory.
14. **Check open source before adopting it.** Recent activity, contributor
    spread, downloads, licence. If it is weak, we build it ourselves.
15. **Science for learning effects.** Questions about timers, repetition or
    feedback are answered from papers (meta-analyses first) with numbers, plus
    a separate honest verdict on whether they transfer to our case.
16. **Plan first.** A complex task or one touching three or more files gets a
    plan, the owner's approval, then code.
17. **Nothing extra.** Build exactly what was asked: no speculative features,
    no abstraction before the third repetition.
18. **Do not cheat the gate.** No linter rule disabled to get green; every
    exception carries its reason. Generated files are never edited by hand. A
    new check is proven to fail once before it is trusted.
19. **Errors.** Trace to the root cause; never swallow an error. Stuck after
    two attempts: stop and explain.
20. **Domain rules.** Content is published only after a human approved it. The
    timer depends on the mode (server-authoritative in an exam, never in
    flashcards). Every student answer is recorded as an event. Every LLM call
    logs its model id, tokens and latency.
21. **Privacy.** Exams and student data live only in the private content
    repository; never in this repository, a public PR or an outside service.
22. **Licences.** Only permissive licences in linked dependencies (MIT,
    Apache-2.0, BSD and the like), because the exe goes to the school's PCs.
23. **Git.** Every change is a branch and a draft PR; conventional commits
    (`feat(...)`, `fix(...)`); a green `check` before every commit; one PR per
    session, then `/clear`.
24. **Documentation.** A README in every folder with code, a CHANGELOG entry
    after every meaningful change, comments in English.
25. **Code.** Functions at most 50 lines, meaningful names, docs on every
    public item, no `unwrap` or `unsafe` in Rust.
26. **Agents.** The main chat plans and decides with the owner; small
    self-contained tasks go to subagents.
27. **The owner's preferences from memory.** Ideas go to [IDEAS.md](IDEAS.md);
    pasted data is saved as is, never repaired; a wish is not an order, only
    explicit decisions are applied; the owner tests by hand later, not per
    step.

## In short

Points 1, 3 and 5 help Claude most: instructions, plus strict checks with clear
errors, plus one command that says whether the work is done. The rest either
saves steps or is a safety net.
