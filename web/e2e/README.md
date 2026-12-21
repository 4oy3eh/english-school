# web/e2e

End-to-end tests with Playwright, axe and Impeccable's detector: every
main page for the roles that use it, at 375 × 812 and 1440 × 900. Each
page must show its `h1` in the role's theme, have no sideways scroll, pass
axe with the WCAG 2.0, 2.1 and 2.2 A and AA rules, and get no finding from
the detector on the rendered page. Why it is built this way:
`docs/DECISIONS.md`, "Design system" and "Impeccable".

Run it with `mise run web-e2e` (part of `mise run check`); once per machine
`mise run web-e2e-setup` installs Chromium's headless shell. The task
builds `dist/` and the debug `server`, then runs
`dev-db -- pnpm run e2e`, so the tests get a throwaway Postgres in
`DATABASE_URL`. Playwright then starts:

| Process  | Address           | What it is                                                                                  |
| -------- | ----------------- | ------------------------------------------------------------------------------------------- |
| `server` | `127.0.0.1:18080` | `target/debug/server` on that database, working directory `e2e/.server/` (the exams' files) |
| `web`    | `127.0.0.1:14173` | `vite preview` of `dist/`, `/api` forwarded to the server (`API_TARGET`)                    |

Other ports than `cargo run -p server` (8080) and `pnpm dev` (5173), so
both may keep running. The config refuses to load without `DATABASE_URL`.

| File                   | What it does                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `playwright.config.ts` | The two processes, a `seed` setup project and one project per viewport (`phone`, `desktop`) depending on it.                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `env.ts`               | Ports, paths, `storageStateOf(role)`, `readSeed()`: what the config, the seed and the tests share.                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `exam.ts`              | The made-up exam of the Rust tests (`crates/server/tests/exam_fixture`), with every item type, and `writeExam`, which writes it with its pictures (the one to colour and draw on is a 320 × 240 PNG made at run time) and recordings.                                                                                                                                                                                                                                                                                                      |
| `seed.setup.ts`        | Creates `teacher` and `student` (`server create-user`), imports the exam (`server import-exam`), logs each role in through the page and saves its session in `.auth/`; as the teacher publishes the exam, makes a deck with cards for the student, opens a lesson and gives the student a test of the exam open for a day; writes their ids to `.auth/seed.json`.                                                                                                                                                                          |
| `impeccable.ts`        | `test` with each worker's Chromium on a free DevTools port (`cdpPort`), and `impeccableFindings`, which runs `impeccable detect --cdp <port> --target <url> --json` on the test's page as it is shown (logged in, at the viewport). Exit 2 gives the findings, any other code but 0 throws.                                                                                                                                                                                                                                                |
| `pages.spec.ts`        | The table of pages (`PAGES`) and the one test each gets per viewport. An axe failure lists `rule: elements`, for example `color-contrast: h1`; a detector failure `rule: element (what it saw)`, for example `gradient-text: h1 (background-clip: text + gradient)`.                                                                                                                                                                                                                                                                       |
| `navigation.spec.ts`   | The shell: `/` leads to each role's first section; each role reaches every section through the main navigation (`aria-current` on the current one); a user's page without a session leads to `/login`, a teacher's page opened by a student to the student's first section; ending a lesson asks first, and "Keep the lesson" keeps it open (on a lesson of the test's own).                                                                                                                                                               |
| `cards.spec.ts`        | Card entry: the teacher adds cards by keyboard (word, Enter or Tab, translation, Enter or "Add card"), fixes a word and removes a card through the dialog, a long translation grows its field and stays one line, and adds cards from a file only after its preview ("Don’t add" adds nothing). Each test makes its own deck through the API.                                                                                                                                                                                              |
| `exam-items.spec.ts`   | The exam preview section by section: each renders, fits the width and passes axe and the detector; a writing task counts words, a pool letter that fits once is disabled for the other question, a key word transformation shows its limits and halves, a row is marked and unmarked; a picture is coloured in its window (axe and the detector on the open window), undone, and closing with changes asks first; a drawing is drawn and its key shows on the picture.                                                                     |
| `editor.spec.ts`       | The exam editor, each test on its own copy of the seeded exam: a published exam edited into version 2, its key saved and published; a question without a key holds "Publish" back and marks its section until a letter is chosen (axe and the detector on the editor at both widths); a change the server refuses (a route answering 500) keeps the teacher in the editor until "Retry" saves it; a picture uploaded under a name in use gets a number. The bank's tests count only the seeded exams, so these copies do not disturb them. |
| `students.spec.ts`     | The "Students" section: a teacher creates an account and the student logs in with it, a new password ends the student's session, a taken username is refused in the dialog, a group is made, edited and deleted ("Keep the group" keeps it), and after 10 wrong passwords the login waits until the teacher clicks "Let in now". Names carry the viewport, so both run side by side. Logging in in a new context starts it with no session: `browser.newContext()` in a test otherwise gets the teacher's `storageState` too.              |
| `assignments.spec.ts`  | Tests: a teacher gives the seeded exam to the two students of a group (found by level, then group, "Choose all shown"), both start it from their own browsers ("Start" asks first), a student not given it sees no test and is refused by the server; once a student started, the test's exam and that student are locked in its form and deleting it is refused inside the dialog. Three logins check passwords with Argon2, so the first test has 90 s.                                                                                  |
| `network.spec.ts`      | The classroom network switch: the real server starts closed; against a fake `/api/network` (opening the real one would bind the PC's addresses, with a firewall prompt on Windows and every test sharing one server) a teacher opens the app and sees each address with its QR code and the firewall note, closes it, and a refusal shows inside the dialog; a student has no switch.                                                                                                                                                      |
| `axe.ts`               | `axeViolations`: axe with the WCAG 2.0, 2.1 and 2.2 A and AA rules, shared by `pages.spec.ts` and `exam-items.spec.ts`.                                                                                                                                                                                                                                                                                                                                                                                                                    |

A page that needs data or a click to reach its state gets a `reach`
step in `PAGES` (opening a card or a deck, choosing a file, joining the lesson room). An axe or
detector rule is never excluded to get green: fix the page, or name the
exception and its reason in `docs/DECISIONS.md` (for the detector, a
waiver with `npx impeccable ignores add-value <rule> <value> --reason`
in `.impeccable/config.json`).

The detector's telemetry is off three ways: `DO_NOT_TRACK=1` in the mise
task and in the call, and `"telemetry": false` in `.impeccable/config.json`
at the repository root, where the call runs. The launcher runs the engine
from `node_modules` (`IMPECCABLE_NO_ENGINE_CONSOLIDATION`), so nothing is
written to `~/.impeccable`.

After a failure, `test-results/` holds a trace per failed test:
`pnpm exec playwright show-trace <path>/trace.zip`. `.auth/`, `.server/`
and `test-results/` are gitignored.
