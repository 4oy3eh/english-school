---
name: ui-review
description: Use after changing a screen in web/, before a PR that touches the UI, or when asked to review named screens. Opens each screen with Playwright MCP for each role, at phone and desktop width, in English and in Russian or Ukrainian, takes screenshots, checks them against docs/DESIGN.md, runs the automated UI gates, and reports findings with a concrete fix each.
---

# UI review against DESIGN.md

The rules live in `docs/DESIGN.md`; this skill checks real screens against
them. Review the screens named in the request, or else the screens the current
branch changed (`git diff main --name-only -- web/src`, then the routes in
`web/src/router.tsx` that render those files).

## 1. Read the rules

Read `docs/DESIGN.md` in full: who uses which screen, both themes, tokens,
language, banned defaults, accessibility. Every finding below cites one of its
rules.

## 2. Make sure the app runs

- Accounts first: one per role the screens need,
  `cargo run -p server -- create-user <name> <teacher|student>`; the password
  goes on stdin as one line (at least 8 characters). With the embedded
  database run it while the server is stopped (both use `.data/`). Reuse
  accounts that already exist.
- Backend: `cargo run -p server` (127.0.0.1:8080, embedded Postgres). Start it
  in the background and wait until it answers.
- Frontend: `cd web && pnpm dev`, then open <http://localhost:5173>; it
  proxies `/api` to the backend.
- Content the screen needs (an exam, cards, a lesson) comes through the app,
  its API or `server import-exam`, never by editing the database by hand.

Stop only the processes you started.

## 3. Screenshots with Playwright MCP

The `playwright` server in `.mcp.json` starts an isolated browser (no saved
profile), so every role logs in again. If its tools are missing, ask the owner
to approve the project servers (`/mcp`).

For each screen, for each role that uses it (DESIGN.md, "Who uses which
screen"):

1. Log in as that role at `/login`.
2. For each size, `browser_resize`: **375×812** (phone) and **1440×900**
   (desktop).
3. For each language: **English**, then **Russian or Ukrainian** (longer
   words find overflow and truncation). Switch with the app's language
   control.
4. `browser_take_screenshot` with `fullPage: true` and a file name
   `.playwright-mcp/ui-review/<screen>-<role>-<width>-<lang>.png`. The folder
   is gitignored.
5. On one size per screen, walk it by keyboard: `browser_press_key` Tab
   through every control and screenshot where focus is unclear.
6. Read `browser_console_messages`; errors are findings too.

Look at every screenshot you take; a screenshot nobody looked at checks
nothing.

## 4. Check against DESIGN.md

For each screenshot and the page snapshot (`browser_snapshot`):

- **Theme per role:** teacher screens dense, student screens and login in the
  student theme; controls at least 44 px high and 8 px apart for students.
- **Tokens only:** no raw colours, arbitrary sizes (`p-[13px]`), other fonts
  or per-component radius; check the changed source with `grep`.
- **Banned defaults:** none of the list (gradients, glass, cards in cards,
  everything centred, emoji icons, all-caps, native `alert`/`confirm`,
  raw `<button>`/`<input>`/`<select>` where a component exists, speed pressure
  for students, placeholder instead of a label).
- **Headings:** exactly one `h1`; no level skipped.
- **Labels:** every control has a visible label or an accessible name.
- **Focus:** visible on every control reached by Tab; nothing unreachable.
- **Correct and wrong:** never by colour alone, always an icon or a word too.
- **Language:** no untranslated interface text in Russian or Ukrainian, no
  overflow or clipped text; exam content (texts, questions, options) stays
  English.
- **Layout at 375 px:** no horizontal scroll, nothing cut off, one task per
  screen for students.

## 5. Automated gates

- `mise run web-e2e`: Playwright with axe and Impeccable's detector (on
  the rendered, logged-in pages) on the main pages at 375 and 1440 px. A
  new screen gets a row in `PAGES` of `web/e2e/pages.spec.ts`, so the
  detector scans it too.
- `cd web && pnpm run lint`: oxlint with `jsx-a11y`.

A failure is a finding with the gate's own message.

## Output

A findings list per screen, most severe first (broken for a role, then
accessibility, then DESIGN.md rules, then polish). Each finding has:

- the screenshot file,
- the DESIGN.md rule it breaks (section and rule),
- a concrete fix (file, component or token to change).

When a screen has no findings, say so plainly for that screen, with the
screenshots that show it. End with the gate results and the list of
screenshots taken.
