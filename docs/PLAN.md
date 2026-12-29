# Plan: porting the old version, then lessons

Goal: everything the old Python version (`../EnglishSchoolLiza`) does for the
school works here, without its mistakes, and the exam is split from the online
lesson. New ideas (`IDEAS.md`) come after that. The trial project that proved
the stack is finished; its history is in `CHANGELOG.md`.

**Status: approved by the owner on 2026-12-20.**

Every step: its own branch and draft PR, conventional commits, `mise run check`
green, a README in new code folders, a CHANGELOG entry. A new gate check is
proven to fail once. A library not yet in `DECISIONS.md` gets a quality check
(the `research` skill) before it is added, and the verdict goes there. Every
step ends with `mise run compile-times` and its edit + build row in
`docs/compile-times.md`; over about 10 s, the cause is found with
`cargo build --timings` and fixed in that step.

## Status

Update this table in the PR that finishes a step.

| Step | State | Needs | Can run in parallel with |
|---|---|---|---|
| 1.1 | Done (design system, UI gates) | — | 6.1 |
| 1.2 | Done (app shell, navigation, page states) | 1.1 | 6.1 |
| 1.3 | Done (card entry, cards from a file, hidden cards) | 1.2 | 2.x, 6.1 |
| 2.1 | Done (every item type and field; colouring and drawing in a full-screen window) | 1.2 | 2.3 |
| 2.2 | 2.2a done (the bank imports from the content folder). 2.2b (all levels) waits for the licensed files | 2.1 | 2.4 |
| 2.3 | Done (year, papers and minutes, search, filters, sort, unpublish, guarded delete; import with size limits and export as `.zip` in the browser) | 1.2 | 2.1 |
| 2.4 | Done (versions, the editing API, the editor page with a form for every item type, copy as a draft) | 2.1 | 2.2 |
| 3.1 | Done: 3.1a (student accounts and groups in the teacher's Students section, a wait after wrong passwords); 3.1b (tests: an exam given to students in a window with extra minutes, "My tests", joining makes the attempt); 3.1c (the classroom network: a switch without a restart, the addresses and their QR codes, the firewall note). Two students on their own phones wait for the owner's manual testing | 2.3 | 4.1 |
| 3.2 | Done: 3.2a (the attempt's time and answers on the server), 3.2b (the runner screen), 3.2c with 3.2d (Listening as a server state machine and its player; the "Done when" tests) | 2.4, 3.1 | 4.1 |
| 3.3 | Done: 3.3a (the grading rules), 3.3b (grading at the submit and by a sweep, the answer events), 3.3c (results for the teacher, marks by hand, CSV), 3.3c2 (add an answer to the key), 3.3d (the report to print, the Cambridge scale from A2 Key to C2) | 3.2 | 3.4, 4.1 |
| 3.4 | Done: 3.4a (the runner records leaving, focus, answers, pastes and inserts; a paste from outside is refused), 3.4b (the rules, the signals on the work page and in the results table) | 3.2 | 3.3, 4.1 |
| 3.5 | Done: 3.5a (text revisions), 3.5b (moves, opens and the device), 3.5c (the paragraphs of a long text on screen) | 3.4 | 4.x |
| 4.1 | Done: 4.1a (jobs in Postgres, the order and the fall through, the log row of every call, the Claude Code skill's routes and the `ai-worker` skill, API stubs); 4.1b (Settings › AI: the teacher's order and on/off of the providers) | 1.2 | 3.x |
| 4.2 | Done: 4.2a (writing marked by AI on the Cambridge scale of its level, the teacher's marks per subscale, the work page's writing block); 4.2b (feedback by skill written by AI, approved by the teacher, in the report; its language in Settings › AI) | 3.3, 4.1 | 4.3 |
| 4.3 | Done: the first experiment (drafts by AI on random Reading and Use of English questions in three languages at a random length, the teacher's satisfied / unsatisfied marks with a reason and a comment, the counts, the approved text in the preview). Listening (VTT transcripts) and pictures later | 2.4, 4.1 | 4.2 |
| 5.1 | 5.1a done (on-site tests on the server), 5.1b done (the live screen on the server), 5.1c done (Listening on site on the server), 5.1d done (on-site tests in Tests), 5.1e done (the teacher's side of the lesson), 5.1f done (the student's side), 5.1g done (checking together), 5.1h done (the gaps the owner decided on 2026-12-24), 5.1i done (picking one's name from a test's link). Done | 3.2 | 4.x |
| 5.2 | Not started; after the queue below (owner, 2026-12-26) | 5.1 | — |
| 6.1 | 6.1a done (hourly dumps and before migrations, retention, `restore` and its test, the exe smoke test restores its own dump); 6.1b (a mirror of the exam files, a daily restore check, a status API) and 6.1c (Settings › Backups, a second copy folder) next | — | any step |
| 7.1 | Not started; later, together with 2.2b (owner, 2026-12-26) | 3.3 | 5.x |

### Next, in order (owner, 2026-12-26)

After the exam days the owner set this order. One PR each, a session each.

1. Done. **The `integrity-review` skill learns from the owner.** It keeps
   the owner's verdicts and reasoning on past cases (in the content
   repository: they name students) and reads them before every review, so
   its signals follow how the owner judges. The cases of the exam days and
   the rules drawn from them are in
   `../english-school-content/students/integrity/`; the skill appends each
   new verdict there.
2. Done. **An AI provider without its key counts as off.** A job that
   failed at the Claude Code worker went back to `pending` while any
   *enabled* provider had not failed on it (`requeue_or_fail` in
   `crates/server/src/ai/jobs.rs`), but an API provider with no key is
   never asked, so the job waited forever. The fix (owner): a provider with
   no key cannot be turned on (Settings › AI shows it off), and retries are
   bounded: when they run out, or no available provider is left, the job
   ends as failed with its error instead of waiting. Done: the server
   refuses to turn on an API without its key or model and counts one as
   off; a job fails after 3 failed calls (`MAX_FAILURES`) or when no
   provider is left.
3. **Behaviour logs of an attempt** (owner, 2026-12-25), done as step 3.5
   (3.5a, 3.5b, 3.5c): every move
   between parts, opening a question, each autosaved revision of a
   Writing text, the paragraph of a long text on screen, the device model
   and screen size once per new browser. Small in storage. The first big
   task after 1–2.
4. **An MCP server for the app**, so Claude controls it through tools
   instead of raw HTTP calls (results, marks, AI jobs, tests, links). The
   owner has not used MCP before: explain it while building. The spec,
   with tool levels and the build order, is written first with the owner:
   `docs/MCP.md` (draft, 2026-12-26; SDK `rmcp` chosen there). Step 1
   built (2026-12-27): `/mcp`, the worker token, `.mcp.json`, the nine
   level 0 tools of group A. Step 2 built (2026-12-27): the AI job tools,
   the `ai-worker` skill on them, `school-server` for an app on a server
   through an ssh tunnel. Step 3 built (2026-12-27): `check_changes`,
   `apply_changes` and `undo_action` with the journal, as Claude Code's
   own account. Step 4 split in two (owner, 2026-12-27): 4a built
   (2026-12-27): `flag_student` and `withdraw_flag`, Claude's flags on the
   results and the behaviour of a work; 4b built (2026-12-27):
   `behaviour_timeline` with the numbers `review.py` computed, the parts
   finished and not reviewed in `inbox`. Step 5 built (2026-12-27):
   `key_mismatches`, `propose_key_answer`, and the teacher's list of
   Claude's key proposals on a test's results, approved or rejected. Step 6
   built (2026-12-27): `colouring_work`, a student's colouring drawn as a
   PNG under its line art (tiny-skia) for Claude to mark. Step 7
   built (2026-12-27): `reset_attempt` (a new empty attempt, the old kept
   as replaced, a teacher's route), `free_student_name` and
   `unlock_student`. Step 8 built (2026-12-27): group D, `import_exam_draft`
   and `edit_exam_draft` (drafts only) and `student_report_data`; the
   `class-test` and `student-report` skills on them. Step 9 built
   (2026-12-27): group E, `find_exam_parts`, `compose_exam_draft` (a draft
   of bank sections), and the changes `create_test`, `open_lesson` and
   `set_test_times`. Step 10 built (2026-12-27): the `mistake-analysis`
   skill and `propose_explanation`, Claude's explanation of a question as a
   draft in the teacher's explanations review, withdrawn by `undo_action`
   while unmarked; `propose_cards` waits for a draft deck. Steps 11 to 13
   built (2026-12-28 and 29): `integrity_flags`, the Listening clues, and
   the last reports of `review.py` (`writing`, `replay`, `devices`,
   `timeline`) in `behaviour_timeline`; `page_translated` in
   `integrity_flags` (2026-12-29). Checked on real attempts (2026-12-29):
   `listening` counts answers with no recording start, `replay` lists the
   Writing by default, the long lists stop at 200 lines and `skip` reads
   on.
5. **Backups (step 6.1)**: the database copied to the teacher's PC every
   hour, free of charge. 6.1a done (2026-12-26); 6.1b and 6.1c next.
6. Later: step 5.2 (together), step 7.1 with 2.2b (IQ tests, all levels),
   shutting the exam server down after 2026-12-28 (dump, restore on the
   PC and check, then delete the droplet).

Parallel steps share no migration number and no screen; the second to merge
rebases, renumbers its migration and regenerates `web/openapi.json`.

## What the old version taught us

From an audit of the old code, its CHANGELOG and `docs/OPERATIONS.md`
(2026-12-20). Each lesson names the step that applies it.

| Problem in the old version | Evidence | Rule here |
|---|---|---|
| The preview was not what the student sees: three separate renderers (runner, review, editor) | `teacher.js:1074`, `editor.js:911` | One component tree for every item type; the preview is a prop (already so in `ExamSection.tsx`). Steps 2.1, 2.3. |
| No student identity across tests: names retyped and PIN cards printed for every exam, no history, PIN lockouts | `persistence/models.py:165`, OPERATIONS §1, §3 | Accounts (done); an exam is assigned to students or groups; every attempt belongs to a student. Step 3.1. |
| Listening reworked or fixed five times: a stuck track froze later parts, replays lost | CHANGELOG 372, 566, 580, 597, 982 | Tracks, plays and locks are a server-side state machine with tests for a failed or interrupted track, built before its UI. Step 3.2. |
| Lost results and races: attempts stuck "grading" forever, the LLM paid twice, a commit after the response; the teacher got a "grade the rest" button | CHANGELOG 496, 739–813 | Commit before responding; grading is an idempotent job per attempt; no recovery button for the teacher. Step 3.3. |
| Running an exam was a chore: `.env`, a tunnel window with a new URL every time, "never close with ×", manual backups | OPERATIONS §1–4 | One exe (done); students on the same network reach it; automatic backups. Steps 3.1, 6.1. |
| Navigation patched late: one long scroll, 8 buttons per row, an 11-block detail page | CHANGELOG 642–680, `teacher.js:1827` | Routes and navigation designed first: bank → exam → students, results, preview, edit. Step 1.2. |
| The editor lost work: per-item save buttons, re-rendering wiped other cards, no unsaved-changes guard, keys typed as `letter: text \| file.png`, 22 native `confirm()`/`prompt()` | `editor.js:47, 110, 741` | Form state per item with autosave, structured inputs for keys, in-app dialogs. Step 2.4. |
| A "typo fix" on published content changed the key; drafts with attempts were re-keyed | CHANGELOG 609–622 | Content versions; an attempt points to the version it was taken on. Step 2.4. |
| Vanilla JS sprawl: 140 functions and 30–40 globals per file, load-order coupling, logic written twice (Python and JS), tokens copied per page, 3 media queries | `exam.js`, `teacher.js`, CHANGELOG 671 | Typed modules and generated API types (done); a design system and i18n from the first screen. Step 1.1. |
| Anti-cheat with an LLM verdict inside the app: false flags, prompt-injection hardening, the API key carried into logs and the dashboard through the URL | CHANGELOG 721–736 | Telemetry and deterministic rules in the app; the deeper analysis by Claude Code from outside it, no LLM key in the app for that. Step 3.4. |
| Children typed PINs on phones; 5 wrong tries locked them, and a classmate could do it on purpose; the name list was visible to anyone with the link | OPERATIONS §3, `delivery.py:381` | A join code or QR the teacher shows; any lock is lifted by the teacher from the room. Step 3.1. |

## What good products do (research, 2026-12-20)

Sources are cited in the step that uses them.

- **Exam runner: copy the real Cambridge digital exam screen**, not an
  invention: timer always on top (minutes and seconds in the last 5 min), a
  review tick per question, unanswered questions marked, free navigation
  until time is up, highlighting in Reading, a word counter in Writing,
  volume in Listening. Cambridge sells its practice as "the only realistic
  experience" of exam day.
  <https://www.cambridgeenglish.org/exams-and-tests/what-to-expect-on-exam-day/digital-exams/>,
  <https://exams-catalunya.com/en/exams-and-tests/cambridge-english-qualifications-digital/digital-exam-features/>
- **Live lesson: a private teacher screen and a shared class screen.** The
  teacher sees answers with names; the class sees them anonymously; the
  teacher picks one to show and discuss, can lock screens with a visible
  countdown, and switches between teacher-paced and student-paced in the
  middle of a session (Pear Deck, Nearpod). Accuracy, not speed, when the
  class answers (Kahoot added an accuracy mode; leaderboards pressure weak
  students).
  <https://docs.goguardian.com/products/pear-deck/use-the-teacher-dashboard>,
  <https://kahoot.com/blog/2025/05/06/teacher-takeover-accuracy-mode/>
- **Teacher admin: show the student's view while setting up, fewer
  options.** Wayground (formerly Quizizz) cut a setup from 7 to 2 minutes
  and raised saves by 70% with no new features.
  <https://wayground.com/blog/how-a-simple-redesign-increased-accommodation-save-rates-by-70>
- **Lessons must feed homework and vocabulary.** Babbel closed live classes
  for individuals in July 2025; Skyeng and Preply put lesson words into the
  student's dictionary automatically.
  <https://www.nerdwallet.com/finance/learn/how-much-does-babbel-cost>,
  <https://help.preply.com/en/articles/5962669-vocabulary-flashcard-tool>
- **Never limit practice.** Quizlet's and Duolingo's paywalls on practice
  cost them reviews and, by Duolingo's own letter, over $50M in bookings.
  <https://investors.duolingo.com/news-releases/news-release-details/duolingo-reports-fourth-quarter-and-full-year-2025-results>
- **Reports from students:** the flag attaches the item, the answer and the
  student by itself; 72% of Duolingo's reports are "my answer should be
  accepted" and only about 15% of those are valid, so triage counts
  duplicates; the reporter hears back personally, declines included.
  <https://blog.duolingo.com/how-user-reports-improve-course-content>
- **UI built by AI** drifts without a written design system; models do best
  on React + Tailwind + shadcn/ui.
  <https://addyosmani.com/blog/how-good-is-ai-at-coding-react-really/>

## Stage 1. UI foundation

Every later screen is built on this, so it comes first and alone.

### Step 1.1. Design system and UI gates

- `docs/DESIGN.md`: who uses which screen (a teacher at a desktop, a child
  on a phone), tokens, density, type scale, banned defaults. `CLAUDE.md`
  tells agents to read it before any UI work.
- shadcn/ui on Base UI (its default since July 2026) with Tailwind v4
  tokens; two themes from one token set: **teacher** (dense) and
  **student** (large touch targets, high contrast, phone first). Quality
  check of each library first (research found shadcn/ui MIT, 131k stars;
  Base UI MIT, 31 contributors with 10+ commits).
  <https://ui.shadcn.com/docs/changelog/2026-07-base-ui-default>
- i18n from the start: the interface in English, Ukrainian and Russian
  (young learners in the old version had it), exam content stays English.
  Library chosen after a quality check.
- Agent tooling: the shadcn skill and MCP, Playwright MCP, and a project
  skill `ui-review` (screenshots at 375 and 1440 px, checked against
  `DESIGN.md`, axe). Impeccable (anti-"AI look" skill and detector,
  Apache-2.0, one main author) or Anthropic's `frontend-design` after a
  short trial on one page.
  <https://github.com/pbakaus/impeccable>
- New gates: oxlint `jsx-a11y` (built in, now off); Impeccable's detector
  on the rendered pages inside the Playwright run (adopted after the trial;
  a scan of `web/src` is regex only, `DECISIONS.md`); Playwright + axe on the main pages at 375 and
  1440 px. axe-core is MPL-2.0 but a test-only tool that is not shipped; the
  exception and its reason go to `DECISIONS.md`. Screenshot comparison
  later, CI-only (fonts differ between Windows and Linux).
- Done when the existing pages (login, exams, flashcards, lesson) use the
  components and both themes, and every new gate failed once.

### Step 1.2. App shell and navigation

- Routes and navigation for both roles, designed before the screens:
  teacher: exams (bank → exam → preview, edit, students, results), lessons,
  flashcards; student: my exams, lessons, flashcards.
- Loading, empty and error states as shared components; in-app dialogs, no
  `confirm()`.
- Done when every existing page sits in the shell and the `ui-review` skill
  passes on each.

### Step 1.3. Card entry like Quizlet

The owner's review of step 1.2: a word and its translation look unrelated,
the labels take much room, and a desktop puts the pair side by side.

- A card is one block: the word, under it the translation, each with a
  small label under its field (still a visible label, `DESIGN.md`). The
  same on a phone and a desktop.
- The deck's cards are listed as such blocks, its words editable; today
  only the cards added in this visit show.
- Under the last card a "+ Card" button adds an empty one. The keyboard
  flow stays: word, Tab or "Next", translation, Enter or "Add"
  (`enterkeyhint`), and the next empty card. No toolbar pinned to the
  phone's keyboard: Safari on iOS 26 misplaces fixed elements around it
  (`DECISIONS.md`, "Deck file format").
- Cards from a file: `.txt`, `.tsv` or `.csv`, one card per line, the word
  and the translation separated by a tab (Quizlet's export, Anki's import;
  a file an AI can write). The browser reads it; a preview shows the new
  cards and the lines it could not read; nothing is added before the
  teacher confirms (domain rule 1).
- A card removed from a deck after a student answered it is hidden from
  the deck and from reviews, its answers kept (`answer_events` must keep
  pointing at it).
- Server: list a deck's cards, change a card, remove a card, add many
  cards at once; a migration for the hidden cards.
- Not in this step: the deck opened as a text file and edited line by line
  waits for the admin role (`IDEAS.md`).
- Done when a teacher on a phone and on a desktop adds cards one by one and
  from a file, fixes a word in an existing deck and removes one, and the
  `ui-review` skill passes on the page.

## Stage 2. Admin with every exam

The teacher's side of the old version. Results are not needed yet; test
data for them is made by hand or by Claude when needed.

### Step 2.1. Every item type and field

- Item types still missing: key word transformation, open writing, colour
  the picture, mark the rows, drawing; writing and colouring stop being
  placeholders. The same component renders the student's view and the
  preview with answers.
- Item fields kept in the JSON but not read yet: points, stem word, max
  words, option shuffle, pictures in matching pools, pool audio, each option
  once, reported skill (Use of English), partial gap fill.
- Done when every imported exam renders every item in preview, and a test
  covers each type's JSON round trip.
- Split in two PRs (owner, 2026-12-20): 2.1a reads and checks every type
  and field on the server and shows all but colouring and drawing; 2.1b
  draws those two on a canvas (pointer events, no library).

### Step 2.2. All levels imported

The import folder is the private content repository,
`../english-school-content/exams` (`CLAUDE.md`, `DECISIONS.md`): one folder
per exam, its JSON with the `assets/` folder next to it. A2 Key, B1
Preliminary and Movers are already there, and the raw Longman CAE iTest disc
in `sources/`.

**2.2a. The bank imports from the content folder** (plan approved by the
owner, 2026-12-24; done 2026-12-24):

- Server: a "content folder" setting, by default `../english-school-content`
  next to the code; for the exe on the teacher's PC it is chosen in Settings.
  One route lists the exams in its `exams/` (name, level, already in the
  bank or not); another imports one through the existing `import_exam`, so
  it becomes a draft (domain rule 1). Teachers only; a folder is named only
  as the list gives it, so no path leaves the content folder.
- Web: on the bank page a "From the content folder" block with "Import" for
  each exam; Settings shows the chosen folder.
- Tests: an integration test on a temporary folder (listing, import, a
  known exam, a name outside the list refused); an e2e test with a mocked
  server.
- Done when the three exams in the content repository are imported from the
  bank page without picking files.
- As built: Settings got a second page, "Content", where the folder is
  set; the bank's block links to it. An import refuses a Git LFS pointer
  in place of a recording or a picture (a clone before `git lfs pull`),
  which would otherwise be stored as a recording that never plays. The
  three exams were imported through the new route on a throwaway server
  (17, 16 and 14 sections, every file).

**2.2b. Every level** (waits for the licensed files):

- Import of Starters, Flyers, B2, C1, C2 besides A2, B1 and Movers. The
  licensed files are on the owner's PC in Germany, access comes later, or
  new copies are found. The two Longman CAE tests are converted by hand with
  Claude Code into `exams/`, as the old version did for A2 and B1.
- Done when every level the school uses is in the bank as a draft.

### Step 2.3. Exam bank

- Filters by level and year, search, sort; import and export of an exam
  through the UI with asset upload (size limits); unpublish; delete guarded
  when attempts exist.
- Papers: the whole test or chosen parts, minutes per part.
- Done when the teacher finds, previews, publishes and unpublishes any exam
  without the command line.
- Split in two PRs (owner, 2026-12-20): 2.3a the bank (year, papers and
  minutes per paper, search, filters, sort, unpublish, delete refused once
  students answered); 2.3b import (JSON and chosen files, size limits)
  and export (`.zip`) through the browser. `docs/DECISIONS.md`, "Exam
  bank".

### Step 2.4. Content editor with versions

- Edit meta, sections, items and keys with structured inputs; reorder;
  copy as a draft. Autosave with a visible saved state; unsaved changes are
  never lost on navigation.
- Content versions: publishing makes a version; an attempt or a lesson
  answer points to the version it used; a change to a published exam is a
  new draft version.
- Done when tests cover autosave, a published exam edited into a new
  version, and old answers still pointing to the old one.
- Split in three PRs (owner, 2026-12-21): 2.4a the versions and the
  editing API, tested on the server; 2.4b the editor page (autosave, the
  unsaved-changes guard, uploads of new files, discarding a draft, the
  title, the sections with every stimulus kind, and the single choice, gap
  fill and matching questions); 2.4c the other item types (key word
  transformation, writing, colouring, mark the rows, drawing without its
  key) and "Copy as a draft" in the bank. `docs/DECISIONS.md`, "Content
  versions".

## Stage 3. Exam: taken alone, graded

The exam as students take it, split from the lesson.

### Step 3.1. Assigning an exam and joining it

- The teacher assigns an exam (or chosen papers) to students or a group,
  with an open and a close time and extra minutes per student. Reopening
  a finished attempt moves to step 3.2, which makes attempts finish.
- A test is one sitting of an exam (owner, 2026-12-21): the exam is the
  template ("A2 Key 2016"), a test is the exam, the time and the
  students ("A2 Key for group 1"); one exam has many tests. Groups and
  levels only filter the students to choose; a student with other
  conditions gets a test of their own. The teacher's "Tests" section and
  the student's "My tests" (`docs/DECISIONS.md`, "Tests").
- Students join with their account; no join codes and no PIN cards. The
  QR the teacher shows holds the address of the login page. Any lock is
  lifted by the teacher.
- The exe can be reached from the classroom network (today it listens on
  `127.0.0.1` only): an option to listen on the local network, the address
  and a QR shown to the teacher, a Windows firewall note.
- Done when two students on other devices join an assigned exam and a
  student not assigned is refused.
- Split in three PRs (owner, 2026-12-21): 3.1a the teacher's Students
  section (student accounts made by the teacher, a new password, groups
  with a name and a level, a light limit on wrong passwords lifted by the
  teacher); 3.1b assigning an exam and joining it (the teacher's Tests
  section, the student's "My tests", the attempt on the published version);
  3.1c the classroom network (a switch, the addresses and a QR, the
  firewall note). `docs/DECISIONS.md`, "Students and groups".

### Step 3.2. Exam runner

- Server timer that never pauses (domain rule 2): deadline is the earlier
  of start + duration and the close time; warnings; submit at the deadline.
- The teacher reopens a finished attempt with extra minutes; its answers
  stay (moved here from 3.1, owner 2026-12-21).
- One timer for the whole test, not per paper: the student moves between
  the parts as they like (owner, 2026-12-21). The test's minutes are the
  exam's minutes of its papers unless the teacher set others, plus the
  student's extra minutes.
- Extra minutes given to a student (owner, 2026-12-21): while the attempt
  runs, its deadline moves by them. When its time is over, they wait: the
  student opens the test, presses "Start", and the added minutes run from
  then, the answers kept and the test resumed where it stopped. This
  logic gets tests of its own (the owner asked). The close time cuts only
  the test's own minutes; the student's extra minutes and minutes given
  later always run in full, even past it (owner). The teacher gives
  minutes with "Give time" on the student's row of the test; the form's
  extra minutes change only before the student starts (owner).
- Screen like the Cambridge digital exam: one part per screen, question
  navigator, review tick, unanswered marked, review screen before submit,
  highlighting, word counter, volume.
- Answers saved with retry and a visible saved state; a reload resumes the
  attempt.
- Listening as a server state machine first (tracks in order, the order
  strict as in Cambridge while the other parts stay free (owner), play limits,
  locks, a sound check, progress that survives a reload, resume or skip a
  failed track), then its UI.
- Done when tests cover the deadline, a reload mid-exam, a failed track,
  and a play limit that a reload cannot reset.
- Split in four PRs (owner, 2026-12-21): 3.2a the attempt's time and
  answers on the server (the time ledger and its tests, saving, submit,
  "Give time", the exam without its keys); 3.2b the runner screen and the
  attempt's state in the teacher's test; 3.2c Listening (the state
  machine, then its UI); 3.2d the tests of "Done when" (into 3.2c if
  small; it was, owner 2026-12-21). `docs/DECISIONS.md`, "Exam runner".
- Where "Done when" is tested: the deadline in `attempts/time_tests.rs`,
  `tests/attempts.rs` and the e2e time-up; a reload mid-exam in the e2e
  hand-in test and `the_part_on_screen_is_kept_for_a_reload`; a failed
  track and a play limit a reload cannot reset in
  `attempts/listening_tests.rs`, `tests/attempts.rs` and the e2e
  listening test.

### Step 3.3. Grading and results

- Deterministic grading ported: normalisation, the misspellings the
  Cambridge key accepts, rejected forms, partial answers, answers for the
  teacher, numbers as digits or words, word limits, key word
  transformation halves, the B1 "choose one" writing task.
- Grading is an idempotent job per attempt, committed before any response;
  an attempt never stays "grading".
- Results per exam and per student, manual override, CSV, a printable
  report, the Cambridge scale estimate.
- Writing graded by AI and per-skill feedback come in step 4.2.
- Done when tests cover each grading rule from the old version and a job
  that runs twice grades once.
- Split in four PRs (owner, 2026-12-21): 3.3a the grading rules (pure
  functions, the lesson room on them); 3.3b grading as a job at the
  submit and for attempts whose time ran out, and domain rule 3's answer
  events; 3.3c results for the teacher (per test and per student, the
  answer beside the key, manual override, which "choose one" task counts,
  the review queue, CSV); 3.3d the printable report and the Cambridge
  scale estimate. `docs/DECISIONS.md`, "Grading". 3.3c is split again
  (owner, 2026-12-22): "Add this answer to the key" is 3.3c2.
- The Cambridge scale covers A2 Key and B1 Preliminary as well as B2
  First to C2 Proficiency (Cambridge's guide has all five; the old
  version only the last three); it is on the work page and in the
  report, not in the table or the CSV (owner, 2026-12-22).
- Spelling must be right everywhere, Listening included (owner,
  2026-12-21): the old version's spelling tolerance by key length is not
  ported. An answer not in the key is wrong, and none waits for the
  teacher (owner, 2026-12-22): other right answers go into the key when
  the exam is made (`docs/IDEAS.md`).
- Where "Done when" is tested: each grading rule in `src/grading/*_tests.rs`;
  a job that runs twice grades once in `tests/grading.rs`
  (`a_grading_run_twice_grades_once`, past the sweep's filter too).

### Step 3.4. Integrity: telemetry and rules

The owner marks it important.

- The browser records behaviour during an exam: tab switches, time away,
  pastes, device changes. Events are append-only and
  separate from grading: a flag never changes a score.
- Deterministic rules turn them into flags with the attempt's own numbers
  and links to the raw events, which the teacher sees next to the verdict.
  Rules and thresholds from the old version, minus those that gave false
  flags (CHANGELOG 727–736).
- No LLM inside the app for this; the second opinion is a Claude Code skill
  (after the port).
- Done when tests cover each rule on recorded event sequences and a flagged
  attempt keeps its score.
- Split in two PRs (owner, 2026-12-23): 3.4a the recording, 3.4b the
  rules and the flags. Text copied inside the test may be pasted (as in
  Cambridge's digital exam), text from outside is refused; no fullscreen
  and no fullscreen rules; students are not told. `docs/DECISIONS.md`,
  "Integrity".
- 3.4b: time in another window counts as time away (owner, 2026-12-23).
  Where "Done when" is tested: each rule in
  `src/integrity/rules_tests.rs` (and that grading never reads
  integrity); a flagged attempt keeps its marks in `tests/integrity.rs`
  (`a_flagged_attempt_keeps_its_marks`); the teacher sees the signal in
  `web/e2e/runner.spec.ts`.

### Step 3.5. Behaviour logs of an attempt

Approved by the owner on 2026-12-26.

- Goal: an investigation tells where a student was during any pause,
  whether they reopened a part, how a Writing text was composed, which
  paragraph of a long text was on screen, and which device was used.
  Small in storage (about 150 KB per full B2 paper). No new flags: the
  logs feed the teacher's behaviour list and the `integrity-review`
  skill (suspicion comes from the skill, not a script).
- Owner's decisions (2026-12-26):
  1. Revisions for every item, not only Writing.
  2. Deleted text is kept in the revisions. How long is decided later,
     but retention is possible now: the append-only trigger lets one
     deliberate delete through (tested), with no schedule yet.
  3. Device info once per new browser (first page load with a new
     device id); the export joins it by device id across attempts.
  4. No phone model on the classroom's plain-HTTP network
     (`userAgentData` needs a secure context): screen size and DPR only.
  5. No new flags; the skill reads the logs.
  6. With revisions in place, Writing `answer` events thin out (one per
     10 s per item instead of 2 s), once it is checked that the rules use
     only the first answer per item.
  7. Thresholds: `para` dwell 2 s, scroll settle 1.5 s, a long text is
     taller than the viewport, 8 000 view events per attempt.
- 3.5a, text revisions (server): `answer_revisions`, one row per save of
  any answer, the change from the answer before as one splice in Unicode
  code points (`pos`, `del`, `ins`), so Python replays it with `str`
  slicing; replayed from "" it gives `attempt_answers.answer`. Written by
  the server inside the answer's save; a late lower revision adds no row.
  Caps per attempt: 20 000 rows and 4 MB of inserted text, past which the
  answer still saves with a logged warning. Append-only; retention only
  through `delete_answer_revisions(started_before)`, whole attempts.
  Export: `revisions.csv`; `review.py replay` and exact pauses in
  `writing`. Done when every text of a new attempt replays exactly from
  its revisions and grading provably never reads them: replay over HTTP
  in `tests/revisions.rs`, the splices in `src/attempts/splice_tests.rs`
  (proven to fail once with a byte-indexed position on Cyrillic), the
  isolation in `src/integrity/rules_tests.rs`.
- 3.5b, moves, opens and device: new kinds `part` (the part on screen,
  the review screen too), `open` (focusing a question or opening a gap's
  chooser) and `device_info` (model where the browser gives it, screen,
  DPR) in `integrity_events`; view kinds have their own budget and are
  skipped past it with a 204, never a 413 that loses leaves. The client
  debounces its queue writes and drops view events first. The teacher's
  behaviour list shows them, collapsed. Export: `timeline` names the part
  and question, `parts` shows visits and real time, new `where` and
  `devices` reports. Done when "where was the student in this pause, did
  they reopen Writing" is answered from an export.
  Done (migration 0028). Where it differs from the plan above: the
  device info is sent once per browser by a mark in its storage, set
  only after the server took the event, so a browser from before the
  step reports once too and a lost batch is sent again; only `model` is
  asked of the client hints (no column for `platformVersion`); `part` is
  recorded by the runner's behaviour hook (`useBehaviour`), not inside
  `usePlace`. The thinning (decision 6) found that the rules read two
  kinds of answer: an item's first, and any answer inside a leave (it
  shows the student is back and drops the leave). So the first answer
  after a leave or a return is always recorded, whatever the gap; the
  rest of a text area's answers come at most every 10 s.
- 3.5c, paragraph on screen: kind `para` (`para_from`, `para_to`)
  recorded after scrolling settles for 1.5 s and the range holds 2 s; the
  paragraph rule (blank lines, else single line breaks, from 0) is shared
  by the runner and `review.py`. Done when a reviewer can say which
  paragraphs were on screen during any pause.
  Done (migration 0029). Where it differs from the plan above: a
  paragraph's box is read with `Range.getBoundingClientRect` (one box per
  paragraph, the same overlap as its line boxes); the event's time is when
  the scrolling stopped, not when the dwell ended; when the text leaves
  the middle of the screen, or the part is left, the last paragraphs of
  that part are forgotten, so coming back to the same ones records them
  again (a student going between the text and the questions shows each
  return); reading at the top of a part before any scroll leaves no
  `para` (the `part` event marks it). The passage is the `<p>` marked
  `data-passage`; a gap counts as one character, as its marker in the
  text. Export: `sections.csv` (every part's text); reports count the
  paragraphs from 1, `events.csv` from 0.
- Risks: privacy (deleted text and a fingerprint-grade device record are
  student data; exports stay in the scratchpad); a buggy page flooding
  the table (budgets and caps); cheap phones (no work while scrolling);
  offline saves merge into one bigger splice (accepted, documented in the
  skill); a validation bug in a new kind drops a whole batch (a test per
  kind).

## Stage 4. AI

Every AI task goes through one layer with interchangeable providers, because
the best model and its price keep changing. The main provider is Claude Code
itself, running a skill in its context window; APIs are the alternatives.

### Step 4.1. AI layer: providers and jobs

- An AI task is a job stored in Postgres (kind, input, status, result), so
  nothing is lost or paid twice, and a slow provider never blocks a request.
- Providers behind one Rust trait, open for more: **Claude Code skill**
  (the skill fetches pending jobs from the app, does them in the context
  window and sends the results back), **OpenAI API**, **Claude API**,
  **Gemini API** (the old version's client ported: the key in a header,
  never in a URL). The Claude Code provider is built first; the API ones
  start as stubs and become real when a task needs them.
- The teacher sets the providers' priority in the admin; a job goes to the
  first one that is available and falls through to the next on failure.
- Model names from configuration (domain rule 4); every call logs provider,
  model id, tokens and latency. A Claude Code skill may not see its own
  token counts; what it can report, and the exception, go to `DECISIONS.md`.
- Done when tests with fake providers show the priority order, the fall
  through on failure, a job done once when two workers take it, and the log
  row of every call.
- 4.1a: the jobs, the providers, the worker, the skill's routes, the
  `ai-worker` skill. 4.1b: the teacher's screen for the providers' order
  and on/off (Settings › AI, `/teacher/settings/ai`; the server's side in
  `tests/ai.rs`, the screen in `web/e2e/ai.spec.ts`). Where "Done when" is tested: `crates/server/tests/ai.rs`
  (`a_job_goes_to_the_first_available_provider_in_the_teachers_order`,
  `a_failing_provider_passes_the_job_to_the_next_and_every_call_is_logged`,
  `a_job_is_done_once_when_two_workers_take_it`).

### Step 4.2. Writing graded by AI, feedback per skill

- Writing graded against the Cambridge subscales, and per-skill strengths
  and weaknesses for the teacher, ported from the old version as AI jobs.
  Scores are computed in code; AI writes only the marks per subscale and
  the prose. The teacher can override every mark.
- Student text is fenced as data in the prompt (the old version's
  prompt-injection hardening).
- Done when tests with a fake provider cover a graded essay, a failed job
  retried, and a teacher's override kept after a regrade.
- 4.2a: writing marked by AI on Cambridge's scale of its level (A2 Key to
  C2 Proficiency, A2 Flyers, A1 Movers; the descriptors word for word),
  a task worth its scale's sum, the AI's marks counted at once, the
  teacher's per subscale over them, "Ask the AI again" after a failure;
  the work page's writing block; the `writing.grade` kind of the
  `ai-worker` skill (`DECISIONS.md`, "Writing marked by AI"). Where "Done
  when" is tested: `crates/server/tests/writing.rs`
  (`a_marked_text_counts_the_sum_of_its_subscales`,
  `a_refused_result_goes_to_the_next_provider_and_a_failed_job_is_asked_again`,
  `the_teachers_subscale_mark_is_kept_after_a_regrade`); the screen in
  `web/e2e/results.spec.ts`.
- 4.2b: per-skill strengths and weaknesses, on the work page and in the
  printed report: an `attempt.feedback` job once every mark is in, the
  teacher's approval before the report prints it, stale (and left out)
  once a mark changes until the teacher asks again, in the school's
  language from Settings › AI (`DECISIONS.md`, "Feedback by skill").
  Tested in `crates/server/tests/feedback.rs` and
  `src/results/feedback_tests.rs`; the screens in
  `web/e2e/results.spec.ts`.

### Step 4.3. Explanations, first experiment

- An item gets an explanation (why the answer is right), drafted by a
  Claude Code skill and approved by the teacher before anyone sees it
  (domain rule 1).
- First on random items, to learn what is worth explaining, how many words
  an explanation should have and how often it is right: the teacher marks
  each draft satisfied or unsatisfied and corrects it; the marks are kept.
  Explanations at the students' breakpoints and live in a lesson come
  later.
- Done when the teacher can review a batch of drafts in a few clicks and
  the satisfied share and word counts are visible.
- Built 2026-12-23 (`DECISIONS.md`, "Explanations"): the "Explanations"
  section (`/teacher/explanations`) asks for drafts on 10 random
  questions, each at a length drawn at random (40 or 100 words); "Satisfied:
  approve it" is one click, "Not satisfied" takes a reason, a comment and an
  optional correction; "What the marks show" has the satisfied share per
  length (with the median words of the drafts and of the approved texts),
  per question type and per reason. Stored in English, Ukrainian and
  Russian, shown in English from B2 up. Students see explanations only in
  homework, never during an exam (owner); none sees them yet. Only Reading
  and Use of English without pictures: listening waits for transcripts
  (VTT), pictures for Claude Code to read them. Where "Done when" is
  tested: `crates/server/tests/explanations.rs`
  (`a_batch_of_random_items_is_drafted_marked_and_counted`) and the screen
  in `web/e2e/explanations.spec.ts`.

## Stage 5. Lesson as a mock exam

The owner's lesson: a full or partial mock exam run by the teacher. Two
answer modes, as in step 5b of the trial: **each alone** and **together**.
"Together" (today's shared mode) gets answering in turn and the two screens.

### Step 5.1. Mock exam lesson, each student alone

- The teacher starts a lesson on a whole exam or chosen papers; each
  student solves alone at their own pace with the exam's server timer
  (domain rule 2); the teacher's screen shows progress per student live
  (WebSocket, not polling); then the class checks together.
- Who joins is chosen in this order: a filter by language level, then a
  group at that level, then the group's students (owner's review of step
  1.2; needs the groups and levels of step 3.1). Today the form lists every
  student.
- The teacher switches between teacher-paced and student-paced during the
  lesson.
- Done when an integration test shows two students on different parts and
  the timer running out for both.

**How it is built** (plan approved by the owner on 2026-12-24):

- **Two kinds of test** (owner, 2026-12-24), chosen in the test form:
  - **In a window** (today's tests, step 3.1b): the test is open for a
    span, say a whole day; each student starts when they like and gets the
    full minutes (the official ones unless the teacher changed them).
  - **On site**: everyone at once, with a start time. Every attempt's time
    runs from the test's start, not from the student's "Start": a student
    who comes late has less time, as in a real exam, and the teacher gives
    minutes with "Give time" (3.2a). Before the start the test shows in
    "My tests" with its start time; from the start a student goes straight
    into the runner. The start time is set in the form, or left for the
    teacher's "Start now" on the live screen, which also moves a planned
    start earlier.
- **The lesson's mock exam is an on-site test.** "Each alone" no longer
  keeps answers in the room's memory: the lesson's start form makes an
  on-site test of the chosen papers and minutes for the chosen students,
  and each student sits it as an attempt (step 3.2). The server timer,
  saving with revisions, Listening by the exam's rules (3.2c), the
  integrity events (3.4), grading, results and the report then come as
  they are, and the answer events are those of a test (`mode = 'exam'`).
  An on-site test planned in Tests opens the same live screen. A server
  restart ends the live screen but not the work: the attempts go on, and
  the test's results page shows where everyone got to. The untimed "each
  alone" of trial step 5b goes (domain rule 2). "Together" stays as it is
  until 5.2.
- **Pace**, switched by the teacher at any time (Pear Deck, Nearpod;
  sources under "What good products do"):
  - student-paced: each student moves through the parts freely, as in a
    test;
  - teacher-paced: every student sees the part the teacher shows, and the
    server refuses an answer to another part (`423`), so the rule holds
    for an old or edited client.
  - The timer runs in both.
- **Listening on site** (owner, 2026-12-24): one speaker at the teacher,
  as in a paper exam; everyone hears it at the same moment. The recordings
  play from the teacher's live screen by the exam's rules (3.2c: in order,
  a locked one at most its plays, no pause), and the server keeps the
  tracks for the whole test instead of per attempt. A student's runner
  shows which recording is playing and plays nothing. A test in a window
  keeps each student's own player.
- **The teacher's live screen**: a row per student with online or not,
  the part on screen, answered out of total per paper, time left, and the
  state (not started, working, handed in, time up). It is pushed over a
  WebSocket when a student saves, changes part, hands in or is given
  time, and at each student's deadline (the server wakes at the earliest
  one). Pushes are coalesced to at most two a second; no polling.
- **Who joins**: the lesson's start form and the test form share the
  level, group and students picker (`StudentPicker`, step 3.1).
- **Stop early**: "Stop the exam" hands in every attempt still running
  and closes the test: nobody joins after it, latecomers included (owner,
  2026-12-24).
- **Checking together** once every attempt is finished (handed in, time
  up or stopped): the room goes part by part, and the teacher reveals a
  part's answers. A student sees their own answers and the right ones;
  the teacher sees everyone's answers, and how many got each question
  right; names only when the teacher turns them on, since the teacher's
  screen may be on the projector (owner, 2026-12-24). It records nothing more; the scores are in the test's
  results (3.3).

Sub-steps, one PR each, stacked: each branches from the one before. `main`
keeps working between them: until 5.1e the lesson's start form offered only
"together".

- **5.1a. On-site tests on the server** (done). The migration (the kind
  and the start time of a test). The test API takes and returns them; an
  on-site attempt's time runs from the test's start; joining before the
  start is refused (`409`); "Start now". Tests: two students joining at
  different moments end at the same moment; a late one has less time; a
  window test is unchanged.
- **5.1b. The live screen on the server** (done):
  - Opening: `POST /api/lessons` "each alone" also takes the papers, the
    minutes (`null`: the exam's) and the pace, and makes an on-site test
    of the exam (titled as the exam) waiting for "Start now", with the
    room on it. `POST /api/assignments/{id}/lesson` opens the room of an
    on-site test planned in Tests, or gives the open one.
  - The room keeps the pace and the part the teacher shows (`set_pace`,
    `go_to`); no answers of its own in "each alone" (`answer` and `check`
    refused there until 5.1g).
  - The teacher's snapshot carries a row per student: the attempt's time
    (`null` before joining), the part on screen, the questions answered
    per part. Students' snapshots do not.
  - Every route that changes an attempt or the test (save, part shown,
    submit, resume, join, "Give time", "Start now", "Stop the exam") tells
    the test's room; a track report changes nothing the teacher sees. The teacher's connection reads the progress at most
    twice a second, and wakes at the earliest deadline of a running
    attempt.
  - Teacher-paced: saving an answer to an item outside the part the
    teacher shows is refused with `423 Locked`, a status of its own, so
    the runner does not take it for the end of the time (`409`).
  - `POST /api/assignments/{id}/stop`: "Stop the exam" of an on-site
    test, every running attempt handed in and graded, as by its student.
  - The "Done when" test over the room's WebSocket: two students on
    different parts, the teacher's snapshot showing both, the time
    running out for both (an answer after it refused, both graded, both
    shown as time up); in teacher-paced an answer to another part refused,
    and allowed after the switch to student-paced; "Stop the exam".
- **5.1c. Listening on site on the server** (done). The tracks of an
  on-site test kept by the room and driven by the teacher's player by the
  rules of 3.2c; a student's track report refused on site; the students'
  snapshot shows which recording plays.
- **5.1d. On-site tests in Tests** (in the browser, done). The test form takes
  the kind ("in a window" or "on site") and, on site, the start time
  (empty: the teacher starts it); once a student joined, the kind, the
  start and the minutes stay. The tests' list has "Start now" for an
  on-site test not started yet, after a confirmation. "My tests" shows an
  on-site test before its start ("Starts at ..." or "Starts when the
  teacher starts it") with no Start button, and after it the time that is
  left for everyone. End-to-end test: an on-site test planned, the student
  waiting, "Start now", the student joining with the time running from
  the start.
- **5.1e. The teacher's side of a mock exam lesson** (done). The lesson's start
  form "each alone" (papers, minutes, pace); the live screen: a row per
  student, the pace switch, the part shown, "Start now", "Give time",
  "Stop the exam", and the teacher's Listening player sending `track`.
  End-to-end test with one student through the API.
- **5.1f. The student's side** (done). The runner inside the lesson, following
  the teacher's part when teacher-paced, with no player on site and the
  recording that plays shown. End-to-end test of the whole lesson with two
  browsers, a UI review at phone and desktop width.
- **5.1g. Checking together** (done). The review part by part, on the teacher's
  screen and the students'; its end-to-end test.
- **5.1h. The gaps of 5.1** (done; the owner decided them on 2026-12-24
  after reviewing #47–#53):
  - "Open the lesson" in an on-site test's menu in Tests opens its room
    (`POST /api/assignments/{id}/lesson`), so a test planned there runs
    its Listening from the teacher's speaker too.
  - The lesson's start form uses `StudentPicker` (level, group,
    students), as the test form does.
  - "Stop the exam" closes the test (`stopped_at`): no join after it, the
    test leaves the "My tests" of whoever never joined, and a test not
    started cannot be stopped. The room's snapshots say `stopped`, so a
    student's test ends on the screen at once, not at the next save.
  - Checking together hides the students' names until the teacher turns
    them on; each answer shows with how many gave it.
  - "Give time" is refused (`409`) and hidden once the class checks
    together: it would reopen an attempt while the answers are shown.
  - The pace a mock exam starts with stays student-paced (owner).
- **5.1i. Picking one's name from a test's link** (done; owner, 2026-12-24,
  for the tests of 2026-12-25):
  - A teacher may create a student without a password. A test in a window
    has a link (`/pick/<test>` until 2026-12-25, now
    `/winter-2026/a2-0900-green-apple`; "Students' link" in its menu) that lists
    its students while the window is open.
  - A student picks a free name and makes up a password, which takes the
    name and logs them in; a taken name shows "In progress" and logs in
    only with that password. One statement takes the name, so two
    students picking it at once cannot both get it.
  - A teacher frees a name taken by mistake (Students, "Free the name"):
    the password goes, whoever is logged in under it is logged out, the
    answers stay.

### Exam day, 2026-12-25 (owner, 2026-12-24)

Every group sits its own test in a window for the whole of 2026-12-25,
one attempt, from a link with the list of its names (5.1i). In order:

1. [x] The owner opens a cloud account (DigitalOcean, a 2 vCPU / 4 GB
   droplet in Frankfurt, billed by the second, about $2 for two days;
   research in `DECISIONS.md`, "Exam day on a rented server").
2. [x] Picking one's name from a test's link (5.1i).
3. [ ] The owner tries a test from the link on the PC, as a student (not recorded; the students took the tests from the links).
4. [x] The server on the droplet: the release build with the web inside
   (`bundle`), PostgreSQL on the same machine, HTTPS by Caddy, the
   certificate taken the day before; a load test of 100 students. Hourly
   database dumps on the droplet.
5. [x] A test for each group, from the teacher's ChatGPT answer about it,
   by the Claude Code skill that makes such tests (Cambridge texts and
   writing tasks plus Claude's short tasks on the class's words, the
   teacher approves each, `DECISIONS.md`, "Mixed tests"); the skill asks
   for books when a level has too few. Twelve group tests in the end; the
   C1 group and part of the B1+ test use EngExam papers checked against
   our Cambridge books, because the students may know the free Cambridge
   samples (owner, 2026-12-26).
6. [x] The groups' students as accounts without a password, a test per
   group, the links to the teacher. The window became 2026-12-25 12:00 UTC
   to 2026-12-28 21:59 UTC.
7. [ ] After the window: a dump of the database copied to the PC and
   restored there before the droplet is destroyed (queue item 6).

### Step 5.2. Together: answering in turn, two screens

- The shared mode of step 5b grows turns: students answer one at a time;
  after each answer the class discusses it.
- Two screens: the teacher's shows names, the correct answer and the
  approved explanation (step 4.3); the class screen shows answers without
  names and never the correct answer or the explanation. The teacher picks
  an answer to discuss, and so can a student when the room lets everyone
  control; the teacher locks screens with a visible countdown.
- No timer and no points for speed (discussion mode, domain rule 2).
- Every answer is an event with `mode = 'lesson'` (domain rule 3).
- Done when an integration test shows the turn passing, a student answering
  out of turn refused, the chosen answer reaching every client, and no
  student message ever carrying the key or the explanation.

## Stage 6. Running it safely

### Step 6.1. Backups

- Automatic Postgres backups of the exe's data on a schedule and before
  every migration; restore documented and tested.
- Done when a test restores a backup into an empty data folder.
- 6.1a done (2026-12-26): dumps in `backups/` of the data folder every
  hour while the data changes and before migrations, retention 24 hourly +
  14 daily + 12 monthly, `restore <file>` and `backups`, `tests/backup.rs`
  restores into an empty data folder, the exe smoke test restores the
  exe's own dump. The exam server's dump restores (owner's decision 4).
  Differs from the plan: file names carry seconds (`20261226T101503Z`), so
  two dumps of one kind in a minute never collide; nothing makes a
  `manual` dump yet (the kind exists for 6.1c's button).
- 6.1b: a mirror of the exam files next to the dumps, a daily restore
  check of the newest dump, the backups' status for the app.
- 6.1c: Settings › Backups (status, "back up now"), a second copy folder
  such as a USB drive.

## Stage 7. IQ tests

A separate test family on the exam engine, after the English exams work.

### Step 7.1. IQ runner and scoring

- Timed subtests strictly in order, each with its own server clock; answers
  to a closed subtest refused. Intro, worked example with practice (never
  scored), ready screen.
- Memory subtests: the study picture served only inside its time window.
- Items: draw what is missing (automatic grader, low confidence goes to the
  teacher), mark the rows (a false mark cancels a correct one).
- Norm scoring: raw → scaled per subtest → composites → IQ by age group;
  raw and percent when no norm table is loaded. Licensed booklets, keys and
  norm tables never enter git. Likely split into several steps when it
  starts.

## After the port

When the platform goes to production with real students, in the owner's
order: reports from students on the page with a reply when fixed, the full
Quizlet replacement, the pace reader and help at the breakpoints. Also:

- A Claude Code skill that analyses an attempt's integrity events in the
  context window (a second opinion next to the rules of step 3.4).
- A Claude Code skill for PDF + answer key + audio → draft exam (today done
  by hand with Claude Code, `../EnglishSchoolLiza/docs/INGEST_VIA_CLAUDE_CODE.md`).
- Explanations at the breakpoints the pace reader finds, then live in a
  lesson (after the experiment of step 4.3).
- Generated tasks inside the app, with an eval on a golden set. Until
  then Claude writes tasks in a session on the class's words and the
  teacher approves each test (`DECISIONS.md`, "Mixed tests").
