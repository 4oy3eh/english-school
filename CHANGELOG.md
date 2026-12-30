# Changelog

All notable changes to this project. Format: `## YYYY-MM-DD — summary`,
followed by bullet points.

## 2026-12-30 — web: two npm advisories fixed

- `minimatch` 11.0.18 → 11.0.31 (GHSA-p9q2-3w37-w9wr), within the ranges
  of its dependents.
- `js-yaml` 4.3.2 → 4.3.3 (GHSA-2xrw-5p2q-h55j) through an override in
  `web/pnpm-workspace.yaml`: `orval`, even its latest 8.57.0, pins 4.3.2
  exactly. The gate's osv scan failed on both.

## 2026-12-30 — Flaky tests: e2e, dev-db timeout, leaked Postgres clusters

- `web/e2e/runner-layout.spec.ts`: "the form under the picture" measures
  the picture first, as `pictureBoxes` waits for it to load; the form
  measured before sat where the picture still had no height, and the test
  failed once in the gate.
- `web/e2e/editor.spec.ts`: the scan of the editor with a problem on show
  (sideways scroll, axe, Impeccable) is a test of its own. Together with
  the key check it took 28 s of the 30 s a test has in the gate.
- `web/e2e/impeccable.ts`: the worker's `browser` fixture has no timeout,
  as Playwright's own fixture it replaces: with the default 30 s, closing
  the browsers under the gate's load failed the run.
- `dev-db`: one `initdb`/`pg_ctl` call may take 3 minutes, as in the
  server; 1 minute failed `db-prepare` and the gate on a loaded PC
  ("deadline has elapsed"). `initdb` is the slow call (6.5 s quiet, 0.4 s
  for a start).
- `dev-db`: each run keeps its database in `english-school-dev-db/run-<pid>`
  in the temp folder, locked while it runs; the next run stops the Postgres
  of a killed run and deletes its folder. Killed runs (mise stopping a task
  when a sibling fails, time limits) had left whole clusters in `.tmp*`
  folders (196 on 2026-12-26, about ten thousand files each).
- `dev-db` and `server::db`: no empty `.tmp*` folders left behind.
  `postgresql_embedded`'s default settings create two temporary folders and
  keep them; they are deleted now, and a throwaway server's password file
  sits next to its data folder. A clean `mise run rust-test` left 9 empty
  folders before, none now.

## 2026-12-29 — MCP: `behaviour_timeline` fixed after real attempts

- `listening` lists and counts the answers under a recording with no
  start (`answered_no_start`, `no start N` in the part, `all` and
  `summary`, with the chance of guessing). They were missing, so two
  attempts answered with no audio showed it only in `parts`.
- `replay` without `item` lists the Writing answers and names the others
  with their item ids; one-letter choices no longer take its lines. With
  `part`, it lists that part's answers.
- `replay`, `timeline` and the window list at most 200 lines, not 300,
  to stay within Claude Code's output limit. The new parameter `skip`
  reads on.

## 2026-12-29 — Skill: the review page knows B2 First

- `student-review` converts B2 First marks too (`"exam": "b2-first"`,
  also for Schools): Cambridge's 2019 points, 122–190, Grades A, B, C and
  B1. `scripts/scale.py` keeps per exam its tables, level names, the bar's
  span, ticks and bands, and the footer note; `build.py` draws from them.
  `scale.md` adds the B2 table and its sources.

## 2026-12-29 — Skill: a review page for each student

- The `student-review` skill (`.claude/skills/student-review/`): a
  detailed review of one test, addressed to the student, as one
  self-contained Russian HTML page. It gives the level on the Cambridge
  scale and what was missing, where the time went, each mistake with its
  trap and a one-line lifehack, Writing errors apart from C1 upgrades with
  what each subscale needs for +1 and +2, and three main tips. A student with anything annulled
  in the test gets no page; a flag without proof gets one neutral line. The pages go only to the private content repository.
- `scripts/build.py` builds the pages from a manifest, with a scale bar
  per paper and the Geist font embedded; `scripts/scale.py` converts raw
  marks as Cambridge does; `scale.md` holds the scale's history and the
  C1 Advanced conversion points with sources.
- `docs/MCP.md`, group F, plans `review_page_data` and
  `propose_review_page`, so an agent can do the review through MCP alone;
  `docs/IDEAS.md` lists the idea as in progress.

## 2026-12-29 — MCP: `integrity_flags` flags a translated page

- `integrity_flags` gains the sign `page_translated`: the browser
  translated the test page. Questions answered while it was translated
  make it an annul, with those questions named to annul; a translation
  with no answer during it is a suspicion (owner). The events exist only
  since the app asks translators not to translate its pages, so each one
  was turned on by the student.

## 2026-12-29 — MCP: Writing, saves, devices and every event

- `behaviour_timeline` gains the last reports of the `integrity-review`
  skill's `review.py`: `writing` (each Writing text from its saves: speed,
  the largest insert, deletions, the keyboard's counts and every pause
  placed in the text), `replay` (every save of one answer, or of every
  answer, with the text at each pause), `devices` (each browser of the
  attempt: screen, model, page loads, and the other attempts taken on it)
  and `timeline` (every event with its gap and the part on screen). The
  default gives all but `replay` and `timeline`, which stop at 300 lines
  and count the rest. The student's texts in them come fenced.
- The skill reviews from MCP alone on this app. `export.sh` and
  `review.py` stay for the exam server, whose build is older.

## 2026-12-29 — MCP: Listening answers against their clues

- The app stores when each Listening answer is heard (migration 0040),
  from the content folder's `assets-src/listening-clues.json`, made with
  the exam by the content repository's `tools/listening_clues.py`.
  `import_exam_draft`, the bank's content folder and `server
  import-exam` store them with a new exam. The new MCP tool
  `import_listening_clues` stores them for an exam already in the bank,
  replacing the old ones. It is journalled and never undone. A clue file
  that names a question or a recording the exam lacks is refused. Only
  the times are stored, never the words heard.
- `behaviour_timeline` gains the report `listening`. It places each
  answer before its clue, in time with it (up to 30 s after its end) or
  far from it. It counts the answers during, right after, late and far
  after the recording, with the chance of guessing them, and shows the
  batches entered after the end with what would make each a sign. A
  copied test and a key widened later find the clues by what the
  question asks.
- `integrity_flags` gains four Listening signs: `before_clue` (annul),
  `far_right` (annul), `never_played` (annul, unless the recording was
  played to the class aloud) and `changed_after` (suspicion, never
  annul, R24 amended).
- The `integrity-review` skill reads Listening from MCP. `review.py
  listening` stays for exports from an older app.

## 2026-12-29 — Integrity: the keyboard's own text is no longer flagged

- A keyboard's text of 12+ characters that is on the page or in a field
  already (the student moving their own text) is recorded as an allowed
  `paste` with `input_type` `insertText`, not as an `insert`. Before, the
  rule `text_without_typing` and the MCP `integrity_flags` screening
  flagged it, the latter in the annul tier. The teacher's list of events
  reads "The keyboard put in N characters of the test's own text".
- Events recorded before this change are not rewritten: an `insert` of
  `insertText` from then may still be the student's own text.

## 2026-12-28 — MCP: `integrity_flags`, a screening pass over a test

- New level 0 MCP tool `integrity_flags`: a test (or one student, or a
  group) → per attempt the signs it tripped, each with its tier
  (`suspicion`: dig further; `annul`: a strong sign to rule out false
  alarms first), part, numbers and one line of evidence, annul first; one
  line per clean attempt. 17 signs, from three leaves and a refused paste
  (its text fenced, and whether it was typed in) to answers right beyond
  any chance of guessing, a burst after a silence and rare wrong answers
  shared with another attempt (`docs/MCP.md`, step 11). It reuses the
  behaviour timeline's reports and loads the test once with every peer.
  Never a verdict, never a mark.
- The `integrity-review` skill starts a review with it and inspects only
  the flagged students closely.
- `docs/MCP.md` plans steps 12 (Listening clue times in the database, a
  `listening` report) and 13 (`writing`, `devices` and `timeline` reports,
  the end of `export.sh`), and proposes `notify_student` (a pop-up to a
  student, through an approved batch).

## 2026-12-28 — Integrity review: Listening's 30 s window and answers after the end

- `review.py listening` counts an answer `in time` up to 30 s after its
  clue's end (was 10 s): on 87 real attempts a 10 s window left a third of
  the answers given during the recording `far`, most of them 10–30 s after
  their clue, when the speaker finished the extract.
- Per part and for the paper it counts the answers `before`, `during` the
  recording, `right after` its end (60 s at most), `late` (61–120 s) and
  `far after` (over 120 s), each with how many are right, and ends with the
  student's summary line (`during N, right after N, late N, far after N`).
  The chance by guessing is given for the `before` answers and for the
  `far` ones apart; the sign of `before` rests on that chance, not on the
  count.
- A `batch after the part` (three or more answers after the end, each at
  most 10 s after the one before) is shown with its order and accuracy
  against the student's own in-time answers and the peers. It is a sign
  only when much more accurate, out of question order, right after a leave
  or a silence of minutes, or when answers wrong at the end became right.
- `listening.md` and `limits.md` say so, with how long a decided answer
  stays in mind without notes (Peterson & Peterson 1959, Cowan 2001).

## 2026-12-28 — How a phone's keyboard wrote the answer

- Gap fills, word formation and Writing ask the keyboard for no
  suggestions, autocorrect, capitals or spelling marks (`autocomplete`,
  `autocorrect`, `autocapitalize` off, `spellcheck="false"`). Chrome for
  Android passes the first two to the keyboard as hints; a keyboard may
  ignore them, and nothing turns off its microphone or translator.
- The runner counts how each field's text arrived: inputs of one
  character, of a word (2–11 at once: a suggestion, a swipe), of a phrase
  (12 or more: dictation) and replacements (autocorrect), with their
  characters, and sends them per item as an `input_stats` event when the
  field loses the focus or the page is hidden. Numbers only; migration
  0039 adds the kind and a seven-number `input_stats` column, and the
  server refuses impossible counts (`422`).
- A keyboard's text of 12 or more characters at once from outside the test
  (its clipboard panel, which fires no `paste`, or a dictation committed
  whole) is refused like an outside paste, with the same note, and kept as
  a `paste_blocked` with `input_type` `insertText` and its text. The
  student's own text moved within the test is let in: the paste check now
  also looks at the page's fields.
- The teacher's behaviour list shows both; the `integrity-review` export
  reads `input_stats`, and `review.py writing` gives the share of the final
  text that arrived as whole words or phrases. `DECISIONS.md`, "How the
  text arrived", has the research behind it.

## 2026-12-28 — The browser's page translation blocked and recorded

- Every page of the app asks translators not to translate it:
  `translate="no"` and class `notranslate` on `<html>`, and
  `<meta name="google" content="notranslate">` (owner, after Edge
  translated a Reading test into Russian by itself). The app's own
  interface is in English, Ukrainian and Russian, so no browser translation
  is needed.
- The runner records a translation that happens anyway: `translated` with
  what showed it (`class`: Chrome's `translated-ltr`/`-rtl` on `<html>`;
  `lang`: `<html lang>` rewritten; `font`: Edge's and Google Translate's
  `<font>` wrappers; `sentinel`: a hidden English sentence changed) and the
  language when the translator wrote it, then `untranslated` when every
  sign is gone. Migration 0038 adds the kinds and the columns
  `translated_to` and `detected_by`; read by no rule.
- The teacher's event list shows both ("The browser translated the page
  into ru: answers given while it is translated do not count").
  `behaviour_timeline` has a `translated` report (on by default): each
  translation, its length, how it ended and the questions answered on that
  page meanwhile. `export.sh` exports the columns; `review.py translated`
  prints the same, and `timeline` marks those answers.
- The `integrity-review` skill annuls the answers given while the page was
  translated after this change; a translation before it was the app's
  fault. `limits.md` says what cannot be seen (a phone's camera
  translator, a translator in another window, an extension that does not
  touch the page).

## 2026-12-28 — The text of a refused paste is kept

- When the runner refuses a paste or a drop from outside the test, it still
  refuses it exactly as before, and now also sends the refused text with
  the `paste_blocked` event: its first 4000 code points, the whole length
  still in `chars`. The server refuses a text on any other kind, an empty
  one, a longer one or one with a NUL character (`422`); migration 0037
  adds the nullable column `refused_text` with the same cap as a check.
- The teacher's behaviour list shows the text under the event (with how
  much of it is shown when it was cut). `behaviour_timeline` gives it in
  `away` (the minute after a return) and in `window`, and the
  `integrity-review` skill's export and `review.py` print it (`away`,
  `timeline`, `where`); both fence it as a child's text. The export reads
  the column through `to_jsonb`, so it still works on a server not updated
  yet.
- Events recorded before this change keep only the length;
  `integrity-review`'s `limits.md` says so.

## 2026-12-28 — Integrity review: Listening answers against their clues

- `review.py listening` places every Listening answer against the moments
  its answer is heard on each hearing: `before` the first hearing's clue
  (known before it was heard), `in time` (up to 10 s after a clue) or
  `far` (decided later, no clue near), right or wrong, with counts per part
  and for the paper and the chance of the right `before` and `far` choices
  by guessing.
- The moments come from the private content repository's clue files
  (`exams/*/assets-src/listening-clues.json`, made with the exam by its
  `tools/listening_clues.py` from local word-level transcripts); found
  beside the repository or named with `--clues`. Items are matched to the
  clue file's questions by content (prompt, picture, options), never by
  id, so another group's copy of the same Listening finds them.
- The `integrity-review` skill describes the report and the new sign;
  `limits.md` says what it cannot tell (a play stopped and resumed, clues
  placed by a model's transcript, guessing chances in matching parts).

## 2026-12-27 — MCP server, step 10: explanations of mistakes

- `propose_explanation` writes Claude Code's explanation of why the key of
  one question is right, in English, Ukrainian and Russian, as a draft in
  the teacher's Explanations review, beside the AI's drafts ("Written by
  AI" with the model). Nobody else sees it until the teacher approves it.
  It is refused while a draft of the question waits, while an approved
  explanation is current, after the teacher's "not worth explaining", and
  for questions the app does not explain (listening, pictures, writing,
  colouring). Journalled; `undo_action` withdraws a draft the teacher has
  not marked. Claude Code calls it without asking.
- The `mistake-analysis` skill: read a student's or a group's work, group
  the wrong answers by cause (a grammar point, a word, a trap of the
  part), decide which deserve an explanation, and propose them.
- Migration 0036: a withdrawn draft is kept, out of the queue.
- Approved explanations still show only in the exam's preview; students
  get them later, in homework.

## 2026-12-27 — MCP server, step 6: a student's colouring as a picture

- `colouring_work` draws a student's colouring (Movers) as a PNG: the
  strokes under the line art as the student saw it (the line art
  multiplied over them, as on the page), with the key's guidance, the
  palette, the mark now and counts: ink per colour, all ink, and the share
  of ink outside every outlined area. Claude Code looks at it, marks each
  point of the key by the owner's rules, and sends the mark as a
  `set_mark` change. The tool only reads; Claude Code calls it without
  asking.
- The picture is drawn with `tiny-skia` (BSD-3-Clause), the new
  dependency; CSS colour names come from a table of our own. Line art
  that is not PNG is said in the answer, without a picture.

## 2026-12-27 — MCP server, step 7: reset an attempt, free a name, lift a login wait

- `reset_attempt` (a change of `apply_changes`) gives a student a new
  empty attempt at a test: the current one is kept, marked replaced, with
  its answers, events, marks and flags; the student starts again from
  their list of tests. Refused when the student could not start again now
  (the test closed or stopped) or while a mock exam's answers are shown.
  Undone while the student has not started again. The teacher's route
  `POST /api/assignments/{id}/students/{student_id}/reset` does the same.
- Every reader of a student's attempt at a test reads the current one;
  a replaced attempt answers its student `404` and `409`, is still marked
  by the key when its time stops, but gets no AI job. `student_work` lists
  the replaced attempts and reads one with `attempt`.
- `free_student_name` (a forgotten password: the student picks the name
  again and sets a new one; no password passes through Claude) and
  `unlock_student` (lifts the wait after failed logins), never undone.
- An undo of a mark or a feedback approval is refused once a reset
  replaced the attempt it was made on.
- Migration 0035: `exam_attempts.replaced_at`, `replaced_by`, one current
  attempt per student and test.

## 2026-12-27 — MCP server, step 9: tests, lessons and exams of parts

- `find_exam_parts` finds sections of the bank's published exams by
  level, skill, part and topic words, with their exam, paper and number
  of questions.
- `compose_exam_draft` makes a new exam of copies of such sections of one
  level, with their pictures and recordings (a name used by two sources
  is numbered), as a draft only: a teacher previews and publishes it.
- Three new changes of `apply_changes`: `create_test` (a test on a
  published exam for students or a group, in a window or on site, undone
  while nobody joined), `open_lesson` (a lesson room run by a teacher, a
  mock exam or answered together, opened once the batch is applied, never
  undone) and `set_test_times` (a window's times, or an on-site start now
  or stop). Times go in and come back in the school's local time with its
  offset; closing early or stopping says how many students are writing.
- The test routes' save, "Start now" and "Stop the exam" can run in a
  caller's transaction, so the routes and the tools share them. Migration
  0034 adds the journal's kinds.

## 2026-12-27 — MCP server, step 8: exam drafts and report data

- `import_exam_draft` imports an exam of the school's content folder as a
  draft by its folder's name (never a path), as the bank page does, and
  gives its id, what stops it from being published and the preview's
  link. A wrong name lists the folders not in the bank yet.
- `edit_exam_draft` changes an exam's draft, never a published version:
  an item's fields set, items and sections added, removed and reordered,
  all or none. An exam without a draft gets one copied from its current
  version, as in the editor. With no operations it gives the draft's
  outline. Both are journalled and never undone; a teacher publishes the
  draft in the app (domain rule 1).
- `student_report_data` gives what a student's report is written from:
  the next step of the checking, marks per part and per paper, minutes
  allotted and used, the mistakes, the Writing marks and the AI's notes,
  the feedback and the integrity flags with Claude's evidence.
- The `class-test` skill imports and fixes its exams with these tools; the
  `student-report` skill gathers with `student_report_data`, and its
  `export.sh` and `gather.py` are gone.
- The editor's draft changes moved to `exams/draft.rs` and the import can
  run in a caller's transaction (`stage_exam`), so the routes and the
  tools share them. Migration 0033 adds the journal's two kinds.

## 2026-12-27 — MCP server, step 5: the key's wrong answers and proposals

- `key_mismatches` lists the gap answers the key marked wrong at a test
  (and no teacher marked), grouped by question and by answer across the
  students: the place, the question, the key and its accepted variants,
  each wrong answer with how many and who gave it, and its proposal.
- `propose_key_answer` records Claude Code's check of those answers: the
  ones that should count, each with its reason, or none. A proposal never
  changes the key; it waits for the teacher. An answer already proposed,
  approved or rejected is refused; `undo_action` withdraws a check whose
  proposals still wait.
- On a test's results the teacher sees "Answers Claude proposes for the
  key": the question, the answer, the key, how many students gave it and
  Claude's reason, with "Add to the key" (the exam is published with the
  answer and every student who gave it gets the mark, as "Add this answer
  to the key" does) and "Reject". Both ask first.
- `pipeline_status` says whether a work's key gaps were checked and how
  many proposals on its answers wait; its next steps gain `check_key`
  (after the integrity review, before the feedback) and
  `wait_teacher_key`. `inbox` lists the proposals waiting.

## 2026-12-27 — MCP server, step 4b: the behaviour timeline

- `behaviour_timeline` gives the numbers of one student's behaviour at a
  test that the `integrity-review` skill read from `review.py`, computed by
  the server: each leave and the minute after it (`away`), each part's
  visits, time on screen and answer pace (`parts`), read questions answered
  within 2 s of a return against reading time (`returns`), each read
  part's pace against the peers and the pace inversion (`pace`), and where
  the student was between two local times (`from`, `to`). The peers are
  the test's other attempts and the attempts of other tests that share its
  questions by content. The constants are `review.py`'s; on the same data
  both give the same numbers.
- `inbox` lists the parts students finished (moved on after answering, or
  handed in) that Claude has not reviewed for cheating yet.
- The `integrity-review` skill reads those reports through the tool, on
  this PC and on a server; the export and `review.py` stay for Writing,
  replays, Listening, the full timeline and the devices.

## 2026-12-27 — MCP server, step 4a: Claude's integrity flags

- `flag_student` records Claude Code's integrity review of one part of a
  student's attempt, or of the whole attempt: each sign of cheating with
  its confidence (low, medium, high, never "certain") and its evidence. A
  review with no sign says the part was reviewed and is clean. A later
  review of the same part, or of the whole attempt, replaces the flags
  before it; a review during the test says so.
- `withdraw_flag` takes a flag back with a reason. Both are journalled like
  the changes, and `undo_action` puts either back. Claude Code calls them
  without asking: a flag never changes a mark or stops an attempt.
- The teacher sees Claude's flags in a work's "Behaviour" ("Claude's
  review": the sign, how sure, the part, the evidence, the model and the
  day) and Claude's strongest flag in the results table. The student
  never sees them.
- `test_status`, `pipeline_status`, `lesson_status`, `test_results` and
  `inbox` show Claude's flags beside the rules'. `pipeline_status` says
  whether the whole attempt was reviewed, and its next step
  `review_integrity` comes before the feedback. `student_work` gives each
  question's `part_id`.
- The `integrity-review` skill records each review with these tools.
- New tables `integrity_reviews` and `review_flags` (migration 0031).

## 2026-12-27 — MCP server, step 3: changes in batches, journalled, undone

- `apply_changes` makes a batch of changes the owner approved, in order and
  all or none: `set_mark` and `clear_mark` (an item, or a Writing
  subscale), `approve_feedback`, `give_time` (1 to 60 minutes),
  `set_test_students`, `set_group_students` and `add_student`. A change
  that names a student gives the expected name too, and a mismatch refuses
  the whole batch with both names.
- `check_changes` runs the same batch and rolls it back: what each change
  would do, and for a new student the existing students with a similar
  name. It only reads, so Claude Code calls it without asking; it asks
  before `apply_changes` and `undo_action`.
- Every change is journalled (`mcp_batches`, `mcp_actions`) with its
  reason, the model id and the values before and after. `undo_action` puts
  back one change or a whole batch while nothing else changed those values
  since. Minutes given are never taken back.
- The changes are made as Claude Code's own account (new role `assistant`,
  no password, never logs in), through the same functions as the teacher's
  screens, which can now run inside one transaction.

## 2026-12-27 — e2e: one test per exam section

- `exam-items.spec.ts` checks each section of the made-up exam (sideways
  scroll, axe, Impeccable) in a test of its own, with the default 30 s,
  instead of all eight in one test with 120 s. That test took 53 s alone
  and timed out in the local gate under load (2026-12-27, phone and
  desktop). Its trace showed where the time went: Impeccable's detector,
  about 5.5 s a section, in a process of its own and so outside the trace;
  axe took under 1 s. The detector's time grows with the page's DOM and
  CSS, so the sections now spread over the workers instead.

## 2026-12-27 — MCP server, step 2: AI jobs, also on a server

- Four MCP tools for the app's AI jobs: `next_ai_job` takes the oldest job
  whose turn is Claude Code's, `ai_job_picture` gives a picture of the job
  as an image, `finish_ai_job` sends the result (a result of the wrong
  shape comes back with the reason, and the job stays held) and
  `fail_ai_job` passes the job to the next provider. They call the queue's
  own functions, so the lease, the result checks and the `ai_calls` rows
  are as before.
- The `ai-worker` skill takes its jobs through these tools instead of curl.
  The HTTP routes stay for a build without the tools, and the skill keeps a
  section for them.
- `school-server` in `.mcp.json` reaches the app on a server through an ssh
  tunnel, with the server's token copied to a file outside the repository
  (`.claude/mcp/README.md`). `/mcp` stays loopback only.
- `DECISIONS.md`: "a skill takes its jobs over HTTP with curl" is replaced.

## 2026-12-27 — dev-db: no Windows Firewall prompt

- `dev-db` picks the database's port on `127.0.0.1` itself.
  `postgresql_embedded` 0.22 picks it by binding `0.0.0.0`, and Windows
  Firewall asked whether `dev-db.exe` may accept network connections once
  for every new build path: every worktree has its own `target/`, so every
  new worktree asked again. The server has done the same since its
  embedded database came (`free_local_port` in `crates/server/src/db.rs`).

## 2026-12-27 — e2e: traces from CI, closed contexts, repeatable names

- CI keeps `web/test-results` (the traces of the failed end-to-end tests)
  as the `e2e-test-results` download when the gate fails. A failure of
  `students.spec.ts` "a group is made, edited and deleted" [phone] in CI
  (PR #80) left no trace: the dialog after the second "Delete" never
  opened, and about 200 runs here (quiet, CPU slowed 6 times, 2 cores,
  16 workers) did not repeat it.
- That test waits for each dialog to close before it opens the group's
  menu again. Its trace showed the menu clicked while "Edit the group" and
  "Delete the group?" were still fading out (a click intercepted by the
  closing dialog). This closes the overlap; it is not a proven fix.
- `anonymousPage`, a fixture of `test` in `web/e2e/accounts.ts`, opens the
  contexts of `logInAs` and of `pick.spec.ts` and closes them when the test
  ends. Playwright closes only its own `context` fixture: each login left a
  student's running test open in the worker's browser until the worker
  ended, about 18 pages per worker in a full run.
- `nameOf` adds the repeat's number under `--repeat-each`: repeats of a
  test ran side by side with the same names, and the server refused the
  second group ("Another group has this name"), so a test could not be run
  many times at once. `cards.spec.ts` and `editor.spec.ts` name things
  without `nameOf` and still collide under `--repeat-each`.

## 2026-12-27 — MCP server, step 1: read-only tools

- `/mcp` on the app's port (`crates/server/src/mcp/`, SDK `rmcp` 3.17.0):
  stateless Streamable HTTP, plain JSON answers; only from this PC (also
  behind the reverse proxy) and with the AI worker token; `Host` and
  `Origin` checked, so a browser page cannot call it.
- Nine level 0 tools: `inbox`, `lesson_status`, `list_tests`,
  `test_status`, `pipeline_status`, `student_work`, `list_students`,
  `student_tests`, `test_results`. Every answer is structured content and
  the same JSON as text, a student's text comes fenced, every answer about
  a student's test carries the link of the teacher's page, a wrong input
  says what to change.
- `.mcp.json` gains the `school` server; `.claude/mcp/headers.mjs` gives
  Claude Code the token from the data directory (`headersHelper`); the
  tools are allowed by name in `.claude/settings.json`.
- `docs/MCP.md`: what step 1 found (token, structured content, limits);
  `behaviour_timeline` moves to step 4.
- `integrity::read::flags_of_test` gives every flag of a test's attempts;
  the test app of the integration tests has a worker token.

## 2026-12-27 — Docs-only gate

- A change that touches only `*.md` files runs the docs gate
  (`mise run check-docs`: rumdl, typos, betterleaks, large files, agnix),
  about a minute instead of about 16 in CI. `mise run check` picks the gate
  from the changed files (`scripts/changed-scope.sh`, `scripts/check.sh`);
  the old gate is `mise run check-full`.
- CI's `check` and `exe` jobs always run and pick the gate first, so the
  required check still reports; on a docs-only change they skip the Rust,
  web and exe steps.
- New check in both gates: no file over 500 KB (`mise run large-files`).

## 2026-12-26 — An AI provider without its key is off; bounded retries

- `crates/server/src/ai/`: an API provider without its key or model can no
  longer be turned on: `PUT /api/ai/providers` answers `422` with the
  reason, `GET` lists it off with `configured: false`, and the fall
  through counts it as off whatever its saved switch says. Before, a job
  that failed at the Claude Code worker went back to `pending` for such a
  provider and waited forever.
- A job ends as `failed` with its last error when no provider that can be
  on is left untried, or after `MAX_FAILURES` (3) failed calls.
- Settings › AI: the switch of such a provider is disabled and its state
  says why ("Off: the server has no key or model for it, so it cannot be
  turned on."), in English, Ukrainian and Russian.

## 2026-12-26 — The student-report skill

- `.claude/skills/student-report/`: Claude Code writes the short Russian
  reports the owner sends each student or parent by Telegram after a
  test, grouped by group, one copyable block per student under Telegram's
  4096 characters: the marks per skill, what went well, what to work on,
  how the time was used and, only when it happened, copying and not
  trying.
- The skill writes a report only after Writing is graded, the owner's
  integrity verdicts are applied, the answers right but missing from the
  key are credited with the owner's consent, and the feedback is done and
  not stale.
- The key-gap check judges a misspelt answer by Cambridge's rule for the
  level and the paper, from the official handbooks: in Listening a word
  spelled out on the recording must be exact; other misspellings are
  allowed in A1 Movers and minor ones in B2 First, never in A2 Key, a
  borderline case for the owner in B1 Preliminary; C1 Advanced wants
  correct spelling, US or British; Reading and Use of English want correct
  spelling at every level. The credits are only proposed to the owner,
  after checking the recording's transcript.
- `_typos.toml` skips the skill's two made-up misspelt examples, those
  exact phrases only.
- `export.sh` exports the tests' attempts, marked items and newest feedback
  in a read-only transaction; `gather.py` builds one JSON per attempt.

## 2026-12-26 — integrity-review: answers known before the return, pace inversion

- `returns`: each read question answered within 2 s after a return from
  2 s or more away, with the time the student had for it before leaving
  against the time a fast reader (250 words a minute) needs for its prompt
  and options. Three or more right and too fast is a strong sign: the
  answers came from where the student went (owner's rule, 2026-12-26).
- `pace`: each read part's time against the same part in the other
  attempts, as an index and in words a minute; a part of separate
  questions is timed by the median gap between answers, a long text from
  first seen to its last question. Slower than the peers on the separate
  questions, much faster on the long texts and faster than a native reader
  is a pace inversion: another reader or process did the long parts.
- Peers come from other groups and versions too: a question is matched by
  its content without the id, a part by sharing half its questions
  (`parts` and `returns` count peers right the same way). `SKILL.md` gives
  the query that finds them; the skill reads the owner's rules and cases in
  the content repository first.
- Fix: time away no longer counts while another page of the test is in
  front. A second tab left hidden in the background made the whole span
  "away" in `parts`, `where` and the new reports.
- "Known limits" moves from `SKILL.md` to `limits.md` beside it, which
  the skill reads before the report: with the owner's verdicts (steps 0
  and 7) and the new reports, `SKILL.md` went over the 5000 tokens the
  Agent Skills spec recommends (agnix).

## 2026-12-26 — MCP server spec (draft)

- `docs/MCP.md`: what MCP is, the decisions so far (protocol 2026-07-28,
  the `rmcp` SDK, inside the server at `/mcp`, loopback only, the worker
  token, goal-shaped tools), four levels of tools, the journal with undo,
  the dangers with their answers, the proposed tools for tests, checking
  (key mismatches, Movers colouring, Writing), AI jobs, content and
  reports and the build order.
- The owner's answers in it: writes go in batches the owner approves once
  (`apply_changes`); a wrong answer that should count becomes a key
  proposal the teacher approves in the app; Claude may approve and
  rewrite feedback; the Movers colouring rules from real cases (the point
  is for the object the key names; a small neighbour caught in the colour
  gives 0.5); adding a forgotten student without a password, and to a
  group.
- Small tools that chain (classmates, then their results), every answer
  with a test and a student carries the link of its results page, and the
  tools `student_tests` (every test of a student, newest first) and
  `test_results`; `list_students` finds a student's classmates.
- Changes for a test's times (open or close now), a new test, a lesson
  room, a password reset that frees the name (no password through
  Claude), lifting a login wait; lessons and new tests from the bank or
  generated (`find_exam_parts`, `compose_exam_draft`, generation by a
  skill into the content repository); mistakes, explanations and cards
  split into a skill and two draft tools; TODO for cards; Claude's ideas
  (`inbox`, `lesson_status`, `app_address`).
- `docs/IDEAS.md`: feedback in the student's own language, logins from
  the student's name.
- `inbox` and `lesson_status` approved; explanations per topic later,
  learnt from the teacher's own; cheating checks part by part during the
  test, with Claude's flags written into the app (`flag_student`,
  `withdraw_flag`, a `review_flags` table) and the timeline numbers
  computed by the server instead of `export.sh` and `review.py`.
- `docs/PLAN.md`, `docs/IDEAS.md`, `docs/DECISIONS.md` point to it.

## 2026-12-26 — integrity-review learns from the owner

- `.claude/skills/integrity-review/`: before it weighs any sign, the skill
  reads the owner's verdicts on past cases and the rules distilled from
  them, in the private content repository
  (`../english-school-content/students/integrity/`, `cases.md` and
  `rules.md`: they name students). A rule there overrides a default sign,
  and the report names the rule. After the owner decides on a new review,
  the skill appends the case there, the owner's words quoted verbatim, and
  updates the rules when the reasoning adds one. Without the content
  repository it says so and uses its default signs.
- `docs/PLAN.md`: item 1 of "Next, in order" done.

## 2026-12-26 — README for recruiters

- `README.md` rewritten for people reviewing the project: what it is and
  the exam it ran, iteration 1 in Python and what it taught us, why Rust
  and TypeScript, the school's problems and what the product does for
  each, tests built per class, catching cheating (what is recorded, the
  flags, the `integrity-review` skill, generic example patterns, what is
  deliberately not treated as cheating), finding weak spots (done and
  planned kept apart), how Claude Code writes the code under the spec and
  the gate, engineering highlights, status. The commands and the backups
  section moved under "Run it".

## 2026-12-26 — Backups: hourly dumps, retention, restore (step 6.1a)

- The server dumps its database (`pg_dump -Fc`, the sessions' rows left
  out) into `backups/` of its data folder a minute after the start and
  then whenever the newest dump is over an hour old and the data changed
  (the WAL position moved); and before migrations run on a database that
  has some applied (`before-migration-00NN`). Each dump has an info file
  with its size, SHA-256, last migration, Postgres version, WAL position
  and every table's rows, taken in the snapshot it was dumped from.
  Written as `.partial` and renamed; one log line per run; a failure is
  kept in memory and in `backups/last-failure.json` and never stops the
  server. With `DATABASE_URL` backups are off unless `PG_BIN_DIR` is set.
- Retention keeps the newest dump of each of the last 24 hours, 14 days
  and 12 months that have one (local time; a gap does not count), the
  last 5 dumps before a migration, the last 3 before a restore and always
  the newest.
- `restore <file>` (server stopped) checks the dump against its info
  file, refuses one of migrations this app does not have, dumps the
  current database, restores into a database of its own, checks its
  migrations and row counts, then puts it in place and keeps the replaced
  one as `english_school_replaced_<time>`; the exam files' id sequence
  moves past the files on disk. A dump of the exam server (no info file)
  restores too. `backups` lists the dumps.
- `tests/backup.rs` restores a filled database into an empty data folder;
  a damaged dump and one of a newer app are refused. The exe smoke test
  waits for the exe's first backup and restores it.

## 2026-12-26 — Behaviour logs: the paragraphs of a long text on screen (step 3.5c)

- The runner records which paragraphs of a part's long text stayed on
  screen (`para`: `section_id`, `para_from`, `para_to`, from 0). Nothing
  runs while the student scrolls: 1.5 s after scrolling stops the
  paragraphs in the middle 60 % of the screen are measured once, and they
  count if the same ones are still there 2 s later; only for a text taller
  than the screen, only when they differ from the last ones of that part
  while its text stayed on screen, at most one per 2 s and 600 per page
  load. No element is added around a paragraph, so the highlights stay
  where they are. Migration `0029_paragraph_views.sql`. A view kind: read
  by no rule (the flags stay the same with paragraphs interleaved), within
  the 8 000 view budget, the first to go when the browser's queue is full.
- Paragraphs part at blank lines, or at single line breaks in a text
  without any; the runner and the `integrity-review` skill count them the
  same way.
- The teacher's behaviour list shows "Reading Part 5: paragraphs 3–5 on
  screen" (English, Russian, Ukrainian) after the switch.
- `integrity-review`: `events.csv` carries `para_from` and `para_to`, the
  new `sections.csv` each part's text; `timeline` and `where` print
  "Reading Part 5 ¶2–4" with the paragraphs' first words, and `where` the
  paragraphs last on screen before the window.

## 2026-12-26 — Behaviour logs: parts, questions opened, the device

- The runner records every part shown, the review screen too (`part`),
  every question opened (`open`: a focus or a press on one of its
  controls, or on a gap of a text), and once per browser its device's
  screen and pixel ratio, with the model where the browser tells it
  (`device_info`; never on the classroom's plain `http`). Migration
  `0028_behaviour_views.sql`. No rule reads them: the flags stay the same
  whatever moves are recorded (a test interleaves them). Moves and opens
  have their own budget of 8 000 per attempt; past it they are skipped
  and the leaves are still kept.
- The recorder writes its queue at most once a second (at once when the
  page is hidden) and drops moves and opens first when the queue is full.
  A text area's answer moments come at most every 10 s instead of 2 s,
  except the first answer after leaving or coming back, which is always
  kept: the rules read an item's first answer and an answer during a
  leave (it shows the student is back). A device's info counts as
  recorded only once the server took it, so a lost one is sent again on
  the next load.
- The teacher's behaviour list names the new events in English, Russian
  and Ukrainian; moves and opens show after a switch.
- `integrity-review`: `events.csv` carries the new columns; `timeline`
  names the part and the question, `parts` shows each part's visits and
  time on it, `where` tells where the student was between two times,
  `away` the part before and after each leave, `devices` each browser's
  screen and model across the attempts.

## 2026-12-26 — Every save of an answer kept (step 3.5a)

- `answer_revisions` (migration 0027): each save of any answer stored as
  one splice from the answer before it, in Unicode code points, deleted
  text included, written with the answer in one transaction. A late save
  with a lower revision adds nothing. Per attempt at most 20 000 rows and
  4 MB of inserted text; past that the answer still saves and the server
  logs a warning. Append-only; `delete_answer_revisions(started_before)`
  is the one way to remove rows (whole attempts), for a retention period
  the owner decides later. Grading never reads it (tested).
- `integrity-review`: `export.sh` writes `revisions.csv`; `review.py
  replay` prints every save with what it deleted and inserted and the
  text at each pause, and `writing` places pauses exactly and reports the
  largest single insert and the deleted characters. Older exports still
  load. `SKILL.md` no longer says `history.csv` holds every save, and
  lists the signs the revisions show.
- `docs/PLAN.md`: step 3.5, behaviour logs, with the owner's decisions.

## 2026-12-26 — Plan after the exam days

- `docs/PLAN.md`: the exam-day checklist marked done (the shutdown stays
  open), and the owner's order of the next tasks: the integrity skill that
  learns from the owner, AI providers without a key counted as off,
  behaviour logs, an MCP server for the app, hourly backups; 5.2, 7.1 and
  2.2b later.

## 2026-12-26 — class-test: random answer keys

- `.claude/skills/class-test/`: the multiple-choice items Claude writes
  get their options in a seeded random order (`Exam.random_choice`), and
  the key stays wherever the right option lands. The skill forbids evening
  out the letters by hand: a balanced key is a pattern too (Bar-Hillel &
  Attali 2002). Options keep shuffling per attempt by default.

## 2026-12-25 — The integrity-review skill

- `.claude/skills/integrity-review/`: Claude Code checks finished
  attempts for copying or AI help. `export.sh` exports the attempts'
  behaviour events, answers, answer history and marks in a read-only
  transaction, into the scratchpad. `review.py` prints each time the
  student left the page and the minute after return, each part's pace and
  marks against the peers on the same test, and each Writing text's speed
  with its pauses placed in the text.
- `SKILL.md` lists the signs found on the first real tests: strong, medium,
  and those of honest work. It also lists what the data cannot show, and
  says that every finding gets a confidence level, never "proven", plus
  the oral checks that would settle it.
- The `ai-worker` skill no longer lowers a picture story's mark when a
  child takes one character in the black-and-white pictures for two
  people and the name changes.

## 2026-12-25 — Test links that read well and cannot be guessed

- A test's students' link is now like
  `/winter-2026/a2-0900-green-apple`: the season of the test's window,
  a readable name the teacher chooses (the exam's level when none) and
  two random English words from our own list of 1,250, which are the
  secret. `/pick/<test id>`, where anyone could open another group's
  list by changing the number, is gone.
- The test form has "Name in the students' link"; a new name makes a new
  link. The link's dialog has "New link", which draws new words; the old
  link stops working. A link stays when the test's window moves. Tests
  saved before get a link named by their level when the server starts.
- After 20 links that do not exist within an hour, an address gets
  "Too many wrong links" on every link for the rest of the hour. Behind
  the exam server's proxy the forwarded address counts; from anywhere
  else the header is ignored.
- The server logs every login and every name taken on a link with the
  client's address and browser, and every unknown link and refusal, never
  a password.

## 2026-12-25 — A phone shows every picture of a pool at once

- On a phone, the bar of pictures to choose from ("Choose from", Movers
  Listening Part 3) shows all of them at once, four in a row with the
  letter under each, and never scrolls inside. Before, it showed two rows
  and hid the rest (G and H of eight) below, with no sign that the bar
  scrolled. The same in the teacher's preview; a bar of words is as
  before, and so is the column beside the questions on a computer.

## 2026-12-25 — The preview shows the runner's layout; larger writing pictures

- The teacher's exam preview ("What the student sees") shows the exam as
  the runner does: the strip of part squares under each paper's name over
  and under the part, the part's question buttons, a second task under its
  story, with the answers and explanations added. The list of sections
  beside the part is gone, so the part gets the page's width and lays out
  as on a computer (it laid out as on a phone before). Answers typed in
  the preview stay while moving between parts and tick their squares.
- A writing task with one picture (Movers Reading & Writing Part 6, B1
  Writing Part 1) shows it as large as Movers Listening Part 1's, beside
  the task and held in view; on a phone at full width above the task (it
  was 96 px high there). A story from three pictures (A2 Key Writing
  Part 7) shows them equal and centred in a row, one under another on a
  phone.
- A part's picture may be as high as the screen under the bar (70 % of it
  before), so Movers Listening Part 1's picture is larger.
- A pool's example picture (Movers Listening Part 3) is as
  large as the pool's pictures.
- A form's gap stays on one line with the word before it ("Name of farm:
  Sunny [field]"); a gap prompt without a gap mark has its field at its
  end.
- A second task under its story no longer repeats a short line quoted
  from the story.
- The runner's bar shows a long test title in a smaller type on one line
  (two on a phone), cut with an ellipsis; the whole title is in its
  tooltip and read by screen readers.
- A part whose questions are answered from a pool of pictures (Movers
  Listening Part 3) shows the pool beside the questions, held in view, two
  pictures a row; on a phone as a bar at the screen's foot. Each picture's
  letter is struck through once per question that chose it.
- A picture that only illustrates a part (Movers Listening Part 2's form)
  is shown once above it at the content's width; only a part answered by
  looking at its picture splits the screen.
- Questions whose options are bare letters show them in a row in their
  own order (A, B, C…), not shuffled.
- A gap to write in inside a text (B2 First Use of English Parts 2 and 3)
  is a field in the text, in sync with its question under the text; the
  example gap (0) stays as printed.
- On a phone the colouring window takes the whole screen and gives the
  picture its width: the colours are a single row that scrolls sideways,
  "Undo" and "Clear" are icons with their names in a tooltip.

## 2026-12-25 — The class-test skill checks an import away from the app's data

- The class-test skill runs its check import from a new empty folder:
  `import-exam` writes the assets into `.data/assets` of the folder it runs
  in, so a check run from the repository overwrote the local app's pictures
  and recordings.

## 2026-12-25 — A teacher's quick marks are no longer dropped

- Marking a writing task subscale by subscale, a click on the next mark
  right after the previous one was dropped while the results list
  refetched. A change now ends once the work is replaced.

## 2026-12-25 — The runner's layout: parts strip, pictures, word pools, gaps in the text

- The runner has no side navigator: a strip of part squares ("L1", "RW3",
  "R5") grouped under each paper's name sits over and under the part; a
  square shows the current part, a tick when all its questions have
  answers and a flag when one is flagged. The current part's question
  buttons stay small under the top strip.
- Exam pictures keep their shape (a picture in a flex column was stretched
  to the column's width while its height stayed capped) and a tap opens
  any of them full screen; a tap anywhere or Escape closes it.
- A part built around one picture (Movers Listening Part 1) shows it large
  beside the questions, fixed at the top of a phone's screen; a writing
  task's pictures sit beside it (small at the top on a phone); a word pool
  sits beside the questions (a bar at a phone's foot).
- "Rule icy" (owner): a pool option is struck through once per question
  that chose it, twice for two, and a taken letter may be chosen again
  (it was disabled before).
- Numbered gaps in a text ("(19) ......") are buttons that open a chooser
  in place (options, the struck-through pool, or a field), in sync with
  the questions under the text. A part that prints the same story again
  for a second task (Movers Reading & Writing Part 3) shows that task under
  the story on the same screen.
- A gap fill whose prompt holds one gap ("Name of farm: Sunny ___", `___`,
  `...` or `…`) has its field inside the line. No change to the import
  format.
- A question's own picture in a part whose pool has pictures is as large
  as the pool's pictures (Movers Listening Part 3).
- Typing no longer makes the bar flicker: "Saving…" shows only when a
  save takes more than 0.8 s, "Saved" and "Saving…" take the same room,
  and the answered ticks sit in the buttons' corners.

## 2026-12-24 — Option letters follow the order a student sees

- A student's test (and a mock exam's runner) letters a single choice's
  options A, B, C in the order shown, so shuffled options no longer read
  "A, C, B". The answer saved, the marks and the teacher's views still use
  the option's own key.

## 2026-12-24 — Mixed tests (owner's decision)

- Tests may mix real Cambridge tasks with short tasks Claude writes on the
  class's words and grammar; the teacher approves every test, nothing is
  published automatically. Replaces "real Cambridge exams only"
  (`DECISIONS.md`, `PLAN.md`, `IDEAS.md`).

## 2026-12-24 — Picking one's name from a test's link (step 5.1i)

- A teacher may create a student without a password. "Students' link" in a
  test's menu gives `/pick/<test>`: while the window is open it lists the
  test's students; a student picks a free name and makes up a password,
  which takes the name. A taken name shows "In progress" and asks for the
  password. Migration `0025` (`users.password_hash` may be NULL for a
  student).
- "Free the name" in Students clears a taken name's password and logs out
  whoever used it; the answers stay.
- `docs/PLAN.md` lists the steps of the exam day, 2026-12-25.

## 2026-12-24 — The class-test skill

- `.claude/skills/class-test/`: a test for one class from the teacher's
  ChatGPT answer about it. The answer is saved verbatim; real Cambridge
  long texts and writing tasks at the level come from the books of the
  private content repository (the skill asks for books when a level has
  too few); Claude writes the short word-and-grammar parts on the class's
  words and draws notices as pictures; the exam is checked by importing
  it into a throwaway database and documented task by task. The teacher
  approves every test in the preview.

## 2026-12-24 — AI feedback names a choice's options by their words

- The feedback by skill (step 4.2b) and the explanations (step 4.3) show
  the AI a single-choice question's options, the student's answer and the
  key by their words, without letters, and the prompts tell it never to
  name an option by a letter or its place: each student sees the options
  in an order of their own (PR #57 letters them as shown).
- Feedback written before this change shows as stale and the report
  leaves it out until the teacher asks the AI again; an approved
  explanation shows as stale in the preview.
- The teacher's view of a work keeps the exam's order and keys (owner
  decision, `docs/DECISIONS.md`).

## 2026-12-24 — The gaps of the mock exam lesson (step 5.1h)

- "Stop the exam" closes an on-site test: nobody joins after it, and a
  student's test ends on their screen at once. A test not started cannot
  be stopped. Migration `0024` (`assignments.stopped_at`).
- Checking together shows no names until the teacher turns them on; each
  answer shows with how many gave it.
- "Give time" is refused and hidden while the class checks together.
- "Open the lesson" in an on-site test's menu in Tests.
- The lesson form picks students by level and group, as the test form
  does.

## 2026-12-24 — Checking a mock exam together (step 5.1g)

- Once everyone finished, the teacher shows a mock exam's answers part by
  part: everyone's with names and "Right: N of M" for the teacher, their
  own answers and the right ones for each student.
- A student of a mock exam no longer gets the answer keys from the
  lesson's exam during the test: only the parts already checked carry
  their questions.
- Nobody joins a mock exam's test after its first check.

## 2026-12-24 — The student's side of a mock exam lesson (step 5.1f)

- A student in a mock exam room waits until "Start now", then sits the
  test inside the lesson, following the part the teacher shows when they
  lead (answers elsewhere locked; a `423` save is kept and retried).
- On site the runner plays no recording: "The recording plays from your
  teacher's speaker", and the lesson says which recording plays.
- `GET /api/my/attempts/{id}` gives `on_site`.

## 2026-12-24 — The teacher's side of a mock exam lesson (step 5.1e)

- The lesson form offers a mock exam again: papers, minutes and "You lead
  the parts".
- The teacher's screen of a mock exam: "Start now", "Stop the exam" with
  how many were handed in, a row per student (time counting down, the part
  on screen, answered questions, "Give time"), the pace switch, the part
  shown and its recording played from the teacher's speaker by the exam's
  rules.
- The Listening player reports through a pluggable `Report`: over HTTP in
  the runner, to the room in the lesson.

## 2026-12-24 — On-site tests in Tests (step 5.1d)

- The test form takes the kind ("In a window" or "On site") and, on site,
  the start time; empty, the test waits for the teacher.
- "Start now" in the tests' menu starts an on-site test for everyone,
  after a confirmation; the list shows "On site, from ..." or "On site,
  when you start it".
- Once a student joined, the form locks the kind, and on site the start
  and the minutes; a re-save keeps the start to the second.
- "My tests" shows when everyone starts an on-site test, no "Start" until
  then, and reads the list every 5 s while one waits; starting tells when
  the student's time ends.
- The browser work of step 5.1 is split into 5.1d–5.1g in `docs/PLAN.md`.

## 2026-12-24 — Listening of a mock exam from the teacher's speaker (step 5.1c)

- A mock exam's room keeps the recordings of its Listening paper; the
  teacher's player reports to it with a `track` message and the exam's
  rules decide (in order, a locked recording at most its plays, no
  pause). Every snapshot carries the tracks, so students see which one
  plays.
- On site a student's own track report is refused (`409`) and the
  attempt gives no tracks; the room's shared play, pause and seek are
  refused in a mock exam.

## 2026-12-24 — The live screen of a mock exam on the server (step 5.1b)

- A lesson "each alone" is now a mock exam: opening it makes an on-site
  test of the chosen papers and minutes, waiting for "Start now", and the
  students sit it as attempts with the server timer. The room keeps no
  answers of its own; its exam has the test's papers only.
- `POST /api/assignments/{id}/lesson` opens the room of an on-site test
  planned in Tests (one room per test).
- The teacher's view of the room carries a row per student: the time, the
  part on screen, the questions answered per part; it follows every save,
  part shown, submit, join, "Give time" and "Start now", at most twice a
  second, and the deadlines.
- Pace: teacher-paced lets students answer only in the part the teacher
  shows (`423` otherwise); `set_pace` switches it during the lesson.
- `POST /api/assignments/{id}/stop` ("Stop the exam") hands in and grades
  every running attempt of an on-site test.
- The lesson's start form offers only "together" until the mock exam's
  form (step 5.1e).

## 2026-12-24 — On-site tests on the server (step 5.1a)

- A test is now of one of two kinds: in a window (as before: each student
  starts when they like and gets the full minutes) or on site (everyone at
  once: every attempt's time runs from the test's start, so a student who
  comes late has less time). Migration `0023` adds `assignments.kind` and
  `starts_at`; an on-site test has no window.
- New route `POST /api/assignments/{id}/start`, the teacher's "Start now"
  of an on-site test; joining waits for the start and is refused once the
  student's time from the start is over.
- Once a student joined, a test keeps its kind, and an on-site test its
  start and minutes.
- The test lists and "My tests" show an on-site test's start; the form
  that chooses the kind comes in step 5.1c.

## 2026-12-24 — The bank imports from the content folder (step 2.2a)

- The bank page lists the exams of the school's content folder, the private
  content repository next to the code by default, and imports one as a
  draft with one button, without picking files; an exam already in the
  bank shows as such, a folder without a readable exam shows why.
- Settings has a second page, "Content", where the folder is set or put
  back to the default (`school_settings.content_folder`, migration `0022`).
- New routes `GET`/`PUT /api/exams/content-folder` and
  `POST /api/exams/content-folder/import`, teachers only; a folder is
  imported only by a name the listing gives.
- An import refuses a Git LFS pointer in place of a recording or a picture
  and says to run `git lfs pull`: before, such a file was stored as a
  recording that never plays.

## 2026-12-24 — Private content repository; the platform is not for sale

- Licensed exams, raw sources and student history move to the private
  repository `4oy3eh/english-school-content`, cloned next to this one;
  `.claude/settings.json` gives Claude access to it
  (`permissions.additionalDirectories`). It holds A2 Key 2022, B1
  Preliminary 2022 and Movers 2022 with their assets, and is the import
  folder of step 2.2.
- The platform is a research project and a portfolio for one school, not
  for sale: the wrong "sold to other schools" goal is gone from `CLAUDE.md`,
  `DECISIONS.md`, `deny.toml` and the research skill. The permissive-licence
  rule stays, now for its real reason (the exe goes to the school's PCs).
- The teacher's PC is the server; no always-on server is planned yet.
- Decided how student history comes from the teacher's ChatGPT projects: a
  prompt per class project first, the account export as the fallback.
- Every exam and test, whatever its licence (our own, AI-generated and IQ
  tests too), belongs in the private repository; this one holds only the
  app. The Longman CAE iTest disc's tests are copied there raw, and the old
  version's public repository no longer ships its exams.
- The content repository stores recordings and PDFs with Git LFS; this
  repository stays public. Step 2.2 is split: 2.2a (the bank imports from
  the content folder) is approved and next, 2.2b (every level) waits for the
  licensed files.

## 2026-12-23 — Explanations of questions, first experiment (step 4.3)

- New teacher section "Explanations" (`/teacher/explanations`; on a phone
  in the account menu). "Ask for drafts on 10 random questions" queues
  `item.explain` AI jobs on random Reading and Use of English questions of
  published exams that show no picture; each draft asks for a short (40
  words) or a full (100 words) text at random. The AI explains why the key
  is right in English, Ukrainian and Russian.
- The teacher checks each draft under its question as the student sees it:
  "Satisfied: approve it" in one click, or "Not satisfied" with a reason
  (wrong, too long, too short, hard to follow, not worth explaining), a
  comment and an optional correction. A mark can be changed.
- "What the marks show": the satisfied share, per length with the median
  words of the drafts and of the approved texts, per question type and per
  reason.
- The exam's preview shows an item's approved explanation under it, in
  English from B2 up and in the school's language below; it says when the
  question changed after the text was approved. Students see none yet;
  later only in homework, never during an exam.
- New routes: `GET /api/explanations`, `POST /api/explanations/drafts`,
  `PUT /api/explanations/{job_id}/review`, `GET
  /api/exams/{id}/explanations`. Migration `0021_explanations.sql`:
  `explanation_jobs`, `explanation_reviews`.
- The `ai-worker` skill explains items. Settings › AI says that
  explanations below B2 use the feedback's language.
- The research and the owner's decisions are in `docs/DECISIONS.md`,
  "Explanations"; new ideas (listening through VTT transcripts, pictures
  through Claude Code, reading texts by level, reporting a problem in
  place, the Longman CAE CD) in `docs/IDEAS.md`.

## 2026-12-23 — Feedback by skill, written by AI and approved by the teacher (step 4.2b)

- `server`: once every question of a work that counts has its marks, the
  grading queues an `attempt.feedback` AI job. Per skill the AI writes
  what went well and what to work on, then a summary; the marks come from
  the code. The prompt shows the work's results fenced as data and asks
  for feedback about the tasks, never the person, a pattern only over
  three or more questions, and "no weakness" rather than an invented one.
  A result that does not have every skill of the work, or a text over
  1000 characters, is refused.
- The work page has "Feedback by skill": where the AI's text stands, then
  the text in fields the teacher edits and "Approve for the report". Once
  a mark changes, the text is stale: the page says so, nothing is written
  again by itself, and "Ask the AI again" queues a new job. "Ask the AI
  again" also follows a failure.
- The printed report has the approved feedback only, while it holds for
  the marks; the note on screen says when the report leaves it out.
- Settings › AI picks the school's language of the feedback (English,
  Ukrainian or Russian), since the report is for the parents.
- New routes: `PUT …/students/{student_id}/feedback`,
  `POST …/students/{student_id}/feedback/ai`, `GET`/`PUT
  /api/ai/feedback-language`. Migration `0020_feedback.sql`:
  `school_settings`, `feedback_jobs`, `feedback_approvals`.
- The `ai-worker` skill writes `attempt.feedback` jobs.
- The research behind the prompt's rules is in `docs/DECISIONS.md`,
  "Feedback by skill".

## 2026-12-23 — Writing marked by AI on the Cambridge scale (step 4.2a)

- A writing task is marked on Cambridge's scale for its level, with the
  handbooks' descriptors word for word. B1 Preliminary to C2 Proficiency
  use Content, Communicative Achievement, Organisation and Language, 0 to
  5 each, 20 a task. A2 Key uses Content, Organisation and Language, 15 a
  task. A2 Flyers has one story mark, A1 Movers its two marks. A task is
  worth its scale's sum (it was 5 before). Pre A1 Starters and the
  reasoning test are still marked by hand.
- `server`: a written text gets a `writing.grade` AI job. Its prompt holds
  the scale, the task, the word count and the student's text fenced as
  data with a random id. A result that does not fit the scale is refused:
  the next provider gets the job, and the Claude Code skill gets `422` and
  keeps the job. The AI's marks count at once, and the task's marks are
  the sum of its subscales.
- The work page shows, under a writing task, where the AI's marking
  stands, its feedback, and each subscale with the AI's reason. The
  teacher marks any subscale with buttons 0 to its top. That mark counts
  over the AI's, and it stays through a regrade until the student's text
  changes. "Ask the AI again" appears after the AI failed. While the AI's
  marking waits, the page refreshes every 10 s.
- New routes: `PUT`/`DELETE …/marks/{item_id}/subscales/{name}` and
  `POST …/marks/{item_id}/ai`. A total set with `PUT …/marks/{item_id}`
  is refused for a task marked by subscales.
- The `ai-worker` skill marks `writing.grade` jobs and opens the task's
  pictures from the data directory.

## 2026-12-23 — The teacher's screen for the AI providers (step 4.1b)

- New "Settings" section for the teacher, with an "AI" page
  (`/teacher/settings/ai`): the AI providers in order, each with an on/off
  switch, "Move up" and "Move down", and its state in words ("Ready",
  "Waiting for the skill: it last asked for work 2 hours ago", "Not set
  up" with the environment variables to set). A note says when tasks wait
  because no provider is both on and ready. Each change saves at once.
- `server`: `GET` and `PUT /api/ai/providers`, for teachers only. A new
  order names every provider once (`422` otherwise) and is written in one
  transaction.
- On a phone, "Settings" sits in the account menu: the bottom bar keeps
  five sections, and a sixth label was cut off in Russian.

## 2026-12-23 — AI jobs and providers (step 4.1a)

- `server`: AI tasks are jobs in Postgres. Each job goes to the first
  available provider in the teacher's order (a Claude Code skill first,
  then the `OpenAI`, Claude and Gemini APIs). A provider that fails or
  runs out of time passes the job to the next. Two workers never do the
  same job. Every call is logged with the provider, the model id, the
  tokens and the latency.
- A Claude Code skill (`.claude/skills/ai-worker/`) takes its jobs through
  `/api/ai/jobs/…` with a worker token from the data directory. It reports
  its model id but no tokens: it cannot see them (`docs/DECISIONS.md`, "AI
  layer").
- The API providers are stubs for now. Each is available once its key and
  model are set in the environment (`OPENAI_API_KEY` and
  `AI_OPENAI_MODEL`, and so on). The teacher's screen for the order comes
  in 4.1b.

## 2026-12-23 — Rust tests on one shared database

- `mise run rust-test` runs the tests under `dev-db`: one throwaway
  Postgres for the whole run, each integration test on its own copy of a
  template migrated once per test binary, instead of a Postgres started
  per test. Password hashing is optimized in debug builds too.
  `cargo test -p server`: 723 s → 107 s, and the gate no longer fails on
  database start timeouts under load.
- `dev-db` no longer passes the variables `cargo run` sets for it
  (`CARGO_MANIFEST_DIR`, `CARGO_PKG_*`) to its command: a `cargo` under it
  rebuilt `ring` and about 20 crates above it, and the next `cargo` outside
  rebuilt them back.
- `db-prepare-check` runs after the Rust tests and the e2e in the gate:
  `cargo sqlx prepare` touches the sources of the crates that use sqlx,
  and a build at the same time had to relink a running `server.exe` or
  `dev-db.exe`, which Windows refuses.

## 2026-12-23 — behaviour signals for the teacher (step 3.4b)

- `server`: rules turn the recorded events into signals with the
  attempt's own numbers and the events they rest on: answers right after
  coming back to the test, time away (another tab, app or window), a
  second browser, large pastes from outside refused, text that came into
  an answer without typing or from a script. Thresholds from the old
  version. They never change the marks.
- `server`: `GET /api/assignments/{id}/students/{student_id}/behaviour`
  replaces `…/events`: the signals and the events. The results table
  gets each student's strongest signal.
- `web`: a "Behaviour" block on a student's work, each signal with its
  severity in words, a sentence and its events, and everything recorded;
  the results table shows the strongest signal. English, Russian and
  Ukrainian.

## 2026-12-23 — the runner records behaviour for integrity (step 3.4a)

- `web`: during a test the runner page records when the student leaves
  the page and comes back, when the window loses focus, when an answer
  changes, pastes, and text that came into an answer without typing.
  Lengths only, never the text or the keys. Events wait in the browser
  until the server took them, so a closed page's events come with the
  next load.
- `web`: text copied inside the test can be pasted, as in Cambridge's
  digital exam; a paste or drop from outside is refused with "Only text
  from this test can be pasted."
- `server`: `POST /api/my/attempts/{id}/events` keeps the events in
  `integrity_events` (migration 0017), each once, append-only, apart from
  grading; `GET /api/assignments/{id}/students/{student_id}/events` lists
  them for the teacher. The rules and the flags come in step 3.4b.

## 2026-12-23 — faster rebuilds: less debug info

- Debug builds keep only line tables for our crates and no debug info for
  dependencies: the rebuild after an edit fell from 13.2 s to 10.9 s on
  the development laptop, the server's debug symbols from 234 MB to
  58 MB. Panics still name file and line; the release exe is unchanged.
- `docs/compile-times.md`: where the time goes now, what was measured and
  not taken (the `rust-lld` linker), and that rows up to step 3.3d were
  measured with Defender not scanning the drive.

## 2026-12-22 — the report to print and the Cambridge scale (step 3.3d)

- `web`: a student's work shows the marks by skill and in all, and for
  A2 Key to C2 Proficiency the approximate Cambridge English Scale score
  and CEFR level of each skill and overall, with a note on what the scale
  is (Cambridge's tables for practice tests, a guide, no Speaking).
- `web`: "Print the report" opens an A4 page for the student and the
  parents: the test, the exam, the date, the marks by skill with the
  scale, and each writing task with the student's text and its mark.
  Printed or saved as PDF by the browser; the page's bar and the note
  that tasks wait for marks stay off the paper.
- `server`: the work carries its marks by skill and the scale, from
  Cambridge's conversion guide (ENG/36303/V1/NOV23), now with A2 Key and
  B1 Preliminary, which the old version left out. The overall score needs
  every skill of the exam; a skill below the lowest score no longer
  raises it by being left out.

## 2026-12-22 — "Add this answer to the key" (step 3.3c2)

- `web`: under a gap the key marked wrong, "Add this answer to the key"
  asks first, then puts the student's answer into the exam's key and
  publishes the exam again. The answer counts for this student and for
  every student of the same test who gave it; the panel says how many.
  When the exam's draft has problems, or the question is no longer in it,
  the dialog says so with a link to the editor, and nothing changes.
- `server`: `POST /api/assignments/{id}/students/{student_id}/marks/{item_id}/key`.
  A copied question remembers the question it came from
  (`exam_items.lineage`), so the draft's copy of the question a student
  answered is found even after the draft was reordered.

## 2026-12-22 — results for the teacher (step 3.3c)

- `web`: a saved test has the tabs "Test" and "Results". The results are
  a row per student, the work that waits for the teacher first, with
  where it stands, the marks over every skill and per skill, and
  "Download as CSV". The list of tests links to them and says how many
  works wait for marks.
- `web`: a student's work shows each section as the student saw it, with
  the key and the student's answers, and under each item its marks, why
  the key gave them and the teacher's controls: "Mark right" or "Mark
  wrong", marks typed for the rest, "Use the key's mark", and "Count this
  task instead" in a B1 "choose one" group. The section list marks the
  parts with a task to mark, and the student's text reads at full
  contrast (read only, not greyed out).
- `server`: a mark set by hand counts over the key's and holds while the
  student's answer stays the same; a regrade keeps it. When it turns an
  answer right or wrong, a new answer event replaces the last one, and
  writing gets its event once marked. A blank writing, colouring or
  drawing gets 0 instead of waiting for the teacher.
- `server`: the results as CSV, safe to open in a spreadsheet (a cell
  that would run as a formula is written as text).

## 2026-12-22 — grading at the submit and by a sweep (step 3.3b)

- `server`: an attempt is graded when its time stops: a submit grades it
  before the student hears back, and a sweep at the server's start and
  every minute grades the attempts whose time ran out (after the 10 s in
  which saves are still taken). Each stop is graded once, so a sweep run
  twice changes nothing, and an attempt reopened with more time is graded
  again at its next stop. Marks per item are in `attempt_marks`; writing,
  colouring and drawing wait for the teacher, and the optional writing
  tasks of a part are a B1 "choose one" group.
- `server`: every answer of an exam marked by the key becomes an answer
  event (domain rule 3) with whether it was right and its response time;
  after a reopen only changed answers get new events.
- `server`, `web`: an answer not in the key is wrong; a gap no longer
  sends such answers to the teacher, and the editor and preview lost that
  option. Other right answers go into the key when the exam is made.
  Punctuation around any answer is ignored now.

## 2026-12-21 — the grading rules (step 3.3a)

- `server`: a `grading` module marks an answer by the answer key, ported
  from the old version: case, spaces, typographic quotes and punctuation
  around an answer never decide; numbers in words equal their digits;
  rejected forms, word limits (two answers or too many words score 0),
  partial answers, answers not in the key sent to the teacher; key word
  transformation with word limits, the key word and a mark per half; B1
  "choose one" writing. Spelling must be right everywhere, Listening
  included: the old version's typo tolerance is not ported.
- `server`: the lesson room checks answers with the same rules (it only
  compared case and spaces before).
- `server`, `web`: a gap has "Answers marked wrong" and "The teacher
  checks answers that are not listed" in the editor; the preview shows
  both.

## 2026-12-21 — Listening in the test runner (steps 3.2c and 3.2d)

- `server`: the Listening paper's recordings are a state machine kept by
  the server: they play strictly in order, a locked one at most its
  `plays` times (1 unless the exam says so: a Cambridge file holds both
  hearings) and without a pause; a play stopped by the browser or a reload
  goes on where it stopped without spending a play; a recording that
  fails to load twice is skipped so the parts after it stay reachable.
  The progress is in `attempt_tracks`, so a reload cannot give a play
  back. `POST /api/my/attempts/{id}/tracks/{section_id}` takes the
  player's reports; the attempt lists its `tracks`.
- `web`: the runner plays the recordings with one player for the whole
  test, so a recording goes on while the student moves between parts;
  each part shows its recording's state ("Play the recording", the plays
  left, how far it got, the volume, "Go on with the recording", "Tell
  your teacher"), and a line over other parts says which recording plays.
- `web`: the exam editor sets a recording's plays and "The student
  controls the player" (Young Learners' Task 4, played freely).
- Step 3.2 is done: the deadline, a reload mid-exam, a failed track and a
  play limit a reload cannot reset are tested.

## 2026-12-21 — the test runner (step 3.2b)

- `web`: a student's test at `/tests/$attemptId`, a screen like
  Cambridge's digital exam: the time on top (whole minutes, minutes and
  seconds in the last 5, red in the last one, can be hidden; warnings at
  10 and 2 minutes), one part per screen with "Previous part" and "Next
  part", a navigator with answered and flagged ("Review later")
  questions, highlighting in a part's text, a review that counts what has
  no answer, and "Hand in the test" after a question.
- `web`: answers are saved as they change, typed text a second after the
  typing stops, each with its revision; a failed save is retried with a
  growing wait and the bar says "Saved", "Saving…" or "Not saved. Trying
  again…". The time is counted from the server's milliseconds and reset
  by each save. A reload comes back to the same part; at time up the
  answers left are sent and the test ends by itself.
- `web`: "My tests" opens the test on "Start" and has "Continue the test"
  for a started one; after time up with minutes given, the test offers
  "Start (10 min)" with the answers kept. The teacher's test form shows
  each student's attempt (answering, minutes given, handed in, time is
  up) and "Give time".
- `web`: the main button darkens on hover instead of lightening (white
  text on it was 3.7:1, now above 4.5:1).
- Listening parts play through the plain player until step 3.2c.

## 2026-12-21 — the attempt's time and answers on the server (step 3.2a)

- `server`: an attempt's time is a ledger read at the server's clock: the
  test's minutes (cut by the close time) plus the student's extra ones;
  minutes the teacher gives move a running attempt's end, or wait for the
  student's "Start" once the time stopped, even after the test closed.
  The rules are one pure function with tests of their own.
- `server`: `/api/my/attempts/{id}` gives the student the test's papers
  without answer keys, the answers saved and the time; answers are saved
  per item with a revision (a late retry does not replace a newer one),
  until the time stops; the part on screen is kept for a reload; submit
  and "Start" again. `POST /api/assignments/{id}/students/{student_id}/time`
  gives a student minutes.
- `server`: starting a test keeps the test's minutes of that moment; a
  started student's extra minutes no longer change (`409`). The teacher's
  list shows each attempt's time instead of "joined"; "My tests" shows a
  started test as running, waiting for "Start" or finished, and keeps a
  closed test while its attempt runs or waits. A student sitting a test
  gets the exam's pictures and recordings.
- `web`: the extra minutes of a student who started are read-only in the
  test's form.

## 2026-12-21 — the classroom network (step 3.1c)

- `web`: "Network: open" or "Network: closed" at the foot of a teacher's
  sidebar (an icon in the header on a phone). Its window opens the app to
  the classroom network without a restart and shows each address of the
  PC with its QR code of the login page, and what to do when phones do not
  open it (the same Wi-Fi, the Windows firewall). The app starts closed on
  every run.
- `server`: `GET`/`PUT /api/network` and `GET /api/network/qr?ip=…`
  (teachers only); opening listens on each IPv4 address of the PC on the
  server's port, closing stops those listeners. A server whose
  `SERVER_ADDR` is not loopback stays open.

## 2026-12-21 — tests: an exam given to students, and starting it (step 3.1b)

- `web`: a Tests section for teachers. A test is a published exam with
  chosen papers, its minutes (the exam's unless changed), an open and a
  close time and students found by level and group, each with extra
  minutes. It is made and changed on its own page and deleted after a
  question; once a student started, its exam, papers and that student
  stay and it is not deleted.
- `web`: "My tests" for students: each test with its papers, window and
  time, and "Start" (asks first) while it is open.
- `server`: `/api/assignments` (list, create, change, delete),
  `/api/assignments/exams` (the published exams), `/api/my/assignments`
  and `POST /api/my/assignments/{id}/join`, which makes the student's
  attempt on the published version; a student not in the test gets `404`,
  outside the window `409`. An exam a test uses is not deleted.

## 2026-12-21 — student accounts and groups (step 3.1a)

- `web`: a Students section for teachers. A teacher creates a student's
  account and gives the password, sets a new password (the student is
  logged out everywhere) and lets in a student whose logins wait. Groups
  have a name, a Cambridge level and their students; they are made and
  edited in one dialog and deleted after a question, the students stay.
- `server`: `/api/students` (moved from flashcards; now with the groups
  and the login state), `POST /api/students`,
  `PUT /api/students/{id}/password`, `DELETE /api/students/{id}/lock`,
  `/api/groups`. Groups belong to the school.
- `server`: after 10 wrong passwords in a row a username waits a minute
  from its last failure (`429`); per username, never per address, in
  memory. The login page says to wait or ask the teacher.

## 2026-12-21 — the editor's other question types and copying (step 2.4c)

- `web`: the editor has forms for every question type. Key word
  transformation: the key word, the sentence with its gap, answers in two
  halves with their variants and the word limits (empty: the level's).
  Writing: the points to cover, fewest words, who marks it, "choose one
  task" and the marking guidance. Colouring: the picture, the colours
  with a swatch and what goes where. Mark the row: its picture and
  whether it should be marked. A drawing's task and marks are edited;
  its picture and key are shown and change by export and import, so a
  new drawing is not offered.
- `web`: "Copy as a draft" in the bank's menu makes a new exam and opens
  it in the editor.
- `web`: a question's marks stop at 20, as the server checks.
- `server`: a blank accepted answer accepts nothing. Before, a key word
  transformation with an empty variant of one half took the other half
  alone as right, and a gap with an empty accepted answer took an empty
  answer; a key word transformation now needs both halves typed to be
  published.

## 2026-12-21 — the exam editor (step 2.4b)

- `web`: "Edit" next to "Preview" on an exam's page. A published exam is
  edited as a new draft version ("Edit as a new draft"); lessons keep the
  published one until the draft is published, and a draft of a published
  exam can be discarded after a question.
- `web`: the title, level and year, the sections (every stimulus kind)
  and the single choice, gap fill and matching questions are edited in
  forms that save themselves a second after the typing stops, with
  "Saving…", "Saved" or "Not saved" and "Retry" under each block. Leaving
  the editor with a change the server did not take asks first.
- `web`: what stops publishing shows next to its section and question;
  "Publish" stays off until it is fixed. Sections and questions are added,
  moved with buttons and deleted after a question; pictures and
  recordings are chosen from the exam's files or uploaded from the field.
- `server`: `GET`/`POST /api/exams/{id}/assets` list an exam's files and
  add one (a name in use gets a number); `DELETE /api/exams/{id}/draft`
  discards a draft; each section says whether its questions may be
  reordered (`fixed_order`).
- `server`: two copies of one exam made at once no longer fail with
  `500` (both took the same id).

## 2026-12-21 — exam content versions and the editing API (step 2.4a)

- `server`: an exam has content versions (migration `0009`,
  `exam_versions`): every exam so far becomes its version 1. A published
  version never changes; `POST /api/exams/{id}/draft` copies the current
  version into a draft with new section and item ids, so answers keep
  pointing to the items students saw. Publishing the draft retires the
  version students had; unpublishing retires it too.
- `server`: the draft is changed one field at a time, for the autosave of
  step 2.4b: title, level and year; a section's title, skill and
  stimulus; an item; sections and items added, removed and reordered
  (items only under an empty passage, the old version's rule). A
  half-finished draft is saved; what stops it from being published is
  listed with the exam (`problems`) and publishing is refused with `422`
  until it is fixed. A saved item keeps the fields the server does not use
  yet.
- `server`: `POST /api/exams/{id}/copy` copies an exam as a new draft
  (`<id>-copy`) with its own copies of the files.
- `server`: a lesson room runs the published version; the preview, the
  bank and the export show the current one (the draft when there is one).

## 2026-12-20 — exam import and export in the browser (step 2.3b)

- `server`: `POST /api/exams/import` takes the exam JSON and its files as
  a multipart form, matched by file name (a folder's path is dropped).
  Each file is streamed to a temporary folder that is removed afterwards;
  50 MB per file, 300 MB per request. The answer lists the files the exam
  does not use; a known exam is refused with `409`, a broken one with
  `422` and its reason.
- `server`: `GET /api/exams/{id}/export` streams a `.zip` of `<id>.json`
  and `assets/`, the layout `server import-exam` reads; the JSON carries
  the year and the minutes of each paper. An export imports back into the
  same exam (tested).
- `web`: "Import an exam" in the bank: the exam file, then single files
  or a whole folder, sizes checked first; a `.zip` chosen as the exam
  file is caught with a hint to unpack it. The new draft opens in the
  preview, or the dialog first lists the files it did not use. The row
  menu has "Export (.zip)" and says the answer key is inside. The empty
  bank offers the import instead of the command line.
- New dependencies: axum's `multipart`, `zip` (no compression features),
  `tempfile`; checked in `docs/DECISIONS.md`.

## 2026-12-20 — the exam bank (step 2.3a)

- `server`: an exam has a year (migration `0008`): the file's `year`,
  else the first 19xx or 20xx in its title or id; exams imported before
  get theirs from the title or id.
- `server`: the papers of an exam (Reading & Writing, Reading & Use of
  English, Listening…) follow from its level and its sections' skills, and
  each has its minutes (`exam_papers`): the file's `paper_minutes`, else
  its `duration_minutes` split by the official Cambridge times, else the
  official times. Exams imported before get the official times.
  `PUT /api/exams/{id}/papers` sets them, on a published exam too.
- `server`: `POST /api/exams/{id}/unpublish` takes an exam back to the
  drafts; `DELETE /api/exams/{id}` deletes it with its files. Both are
  refused while a lesson on it is open; delete also once a student
  answered it. The exam list says whether students answered each exam;
  every section says its paper.
- `web`: the bank searches by title, filters by level, year and status,
  and sorts by level, year or title; the choice stays in the address.
  The table shows each exam's year and its papers with minutes; a menu per
  row unpublishes or deletes after a question, and the reason shows in the
  dialog when the server refuses.
- `web`: the preview lists the sections under their papers, sets the
  minutes of each paper ("Whole test: 126 min") and unpublishes a
  published exam.
- `web/e2e`: a second, draft exam is seeded for the bank's tests.

## 2026-12-20 — colouring and drawing on a picture (step 2.1b)

- `web`: a colouring and a drawing show their picture with what is drawn
  so far; a tap opens a full-screen window, so a finger on the picture
  never scrolls the page. Colouring has a brush per colour of the task
  and an eraser, drawing a pen; both have "Undo", "Clear", "Close" (asks
  first after changes) and "Done". Mouse, finger and pen work, one at a
  time. The window uses the student theme, also in the teacher's preview.
- `web`: a drawing is saved in the old version's format
  (`{"w","h","strokes"}`); a colouring as strokes with their colour, a few
  KB instead of the old version's picture of up to 1.2 M characters.
- `web`: the preview shows a drawing's key over its picture (the zones,
  or the square and its lines) and a colouring's key in words; a lesson
  shows both pictures with a note that a teacher marks them.
- `web`: shadcn's `dialog` component, its close buttons changed like
  `alert-dialog`'s so `jsx-a11y` sees their words.

## 2026-12-20 — every item type of the old format (step 2.1a)

- `server`: the importer reads and checks every item type of the old
  version: key word transformation (one gap, both halves of each answer,
  word limits), open writing, colouring (colours only as names or `#hex`),
  mark the rows and drawing (zones and lines on the picture). An unknown
  item type is refused; before, it was stored and shown as a placeholder.
  The pictures of every item type are copied, so a Movers exam imported
  before this change has no colouring picture until it is imported again
  (deleting an exam comes with step 2.3).
- `server`: fields read too: points (defaults 1, 2 for a key word
  transformation, 5 for writing and colouring), option shuffle, stem
  word, word limit, number keyboard, gap picture, partial answers, the
  recording of a listening pool, and the skill a section is reported
  under (migration `0007`, `exam_sections.reported_skill`). A key word
  transformation gets its level's word limits and its sentence split at
  the gap from the server.
- `server`: a lesson checks key word transformations and rows to mark; it
  refuses an answer to writing, colouring or drawing, which a person
  marks.
- `web`: the preview shows the new types and fields with their keys and
  marks: the field inside the key word sentence, writing with a live word
  count, rows with a checkbox, the word to form beside a gap, partial
  answers, pool pictures above their words, a letter already used greyed
  out when each fits once, the pool's recording and a "Use of English"
  badge. A lesson shows writing without a field and says why. Colouring
  and drawing still show a placeholder until step 2.1b.

## 2026-12-20 — a long translation grows its field

- `web`: on the card page a long translation wraps and its field grows
  with it, instead of being cut off in a one-line field on a phone (CSS
  `field-sizing: content` of shadcn's `Textarea`; browsers without it,
  about 12 %, keep one scrolling line). It stays one line of text: Enter
  adds or saves the card, pasted line breaks become spaces.
- `docs`: `DESIGN.md` "Browsers" tells a feature whose absence breaks a
  page (avoided) from a progressive enhancement whose absence keeps the
  old behaviour (allowed), with `field-sizing` as the example.

## 2026-12-20 — card entry like Quizlet (step 1.3)

- `web`: a deck's cards show as blocks, the word above the translation,
  each with a small label under its field, the same on a phone and a
  desktop; before, only the cards added in this visit showed, as text. A
  changed word is saved when focus leaves the field ("Saved"); removing a
  card asks first ("Keep the card" / "Remove the card").
- `web`: under the last card, the empty new card keeps the keyboard flow:
  word, Enter or Tab, translation, Enter or "Add card"; the phone keyboard's
  Enter key says "next", then "done". Nothing is pinned to the keyboard.
- `web`: "Add cards from a file…" reads a `.txt`, `.tsv` or `.csv` file
  (one card per line, a tab between word and translation, as Quizlet
  exports) in the browser; a preview shows the new cards and the lines it
  could not read, and nothing is added before "Add N cards".
- `server`: `GET /api/decks/{id}/cards`; `POST` of the same path takes 1 to
  1000 cards at once, all or none (it took one card); `PUT` and `DELETE
  /api/decks/{id}/cards/{card_id}`. A removed card nobody answered is
  deleted; an answered one is hidden (migration `0006`, `cards.hidden_at`)
  and left out of the deck, the due cards and reviews, its answers kept.

## 2026-12-20 — UI review of step 1.2

- `web`: the sidebar's colour and border run the whole page down; before,
  they stopped after the first screen on a long page. Its content still
  stays on screen while the page scrolls.
- `web`: the teacher's deck list shows "New deck…" first and then the
  decks newest first; it showed the decks oldest first and "New deck…"
  last. The new deck's button says "Create deck and add words", so the
  teacher knows the words come next.
- `docs`: starting a lesson picks a level, then a group, then its
  students (`PLAN.md` step 5.1, after the groups of step 3.1).
- `docs`: step 1.3, card entry like Quizlet: a card as one block, cards
  from a tab-separated file, removed cards hidden with their answers kept
  (`PLAN.md`, `DECISIONS.md` "Deck file format", `IDEAS.md`).

## 2026-12-20 — app shell and navigation (step 1.2)

- `web`: every page of a logged-in user sits in one shell: the role's
  sections in a sidebar from 768 px up, in a bottom bar on a phone; the
  language and the account menu (name, role, "Log out") at the sidebar's
  foot or in a phone header. Teacher: Exams, Lessons, Flashcards; student:
  Flashcards, Lessons. The home page with the greeting is gone: `/` leads
  to the role's first section (Exams, or Flashcards). The teacher's card
  page is called "Flashcards", like its section.
- `web`: routes are guarded before they load (`beforeLoad`): without a
  session a user's page leads to `/login`, a page of the other role to the
  user's own first section. The teacher's pages are nested under
  `/teacher`. A live lesson opens in a focus frame without sections, with
  "Leave the lesson" on top. An unknown address shows "Page not found".
- `web`: loading, empty and failure states are shared components
  (`src/components/states/`); the exam bank, the lessons and the student's
  flashcards say what to do next when they have nothing. The exam preview
  shows a breadcrumb (Exams › the exam) instead of a back link.
- `web`: "End the lesson" asks first in an in-app dialog ("Keep the
  lesson" / "End the lesson"); it used to end the lesson at once. oxlint's
  `no-alert` now fails on `alert()`, `confirm()` and `prompt()`.
- `web`: the shadcn components alert dialog, dropdown menu and empty. The
  sidebar is our own: shadcn's turns into a sheet with English-only labels
  on a phone. 15 new interface strings in Ukrainian and Russian.
- `e2e`: `navigation.spec.ts` checks where each role lands, every section
  reached through the navigation, both guards and the end-lesson dialog;
  the not-found page joins the axe and Impeccable checks.
- `docs`: `DESIGN.md` gains the navigation map (built and planned
  sections), page states and dialogs. `IDEAS.md` gains groups of students,
  a level per student and per skill, the teacher's view of flashcards and
  the lesson room as a shared document with rights per role.

## 2026-12-20 — design system and UI gates (step 1.1)

- `web`: Tailwind v4 and shadcn/ui on Base UI (`base-nova`, neutral with a
  teal accent); components button, input, label, card, alert and badge;
  the Geist font, its OFL notice in `/licenses/frontend.txt`. Tokens in
  `src/index.css`, light only, with `success` and `warning`; two themes,
  teacher (compact, the base) and student (larger spacing and text, body
  text at least 7:1, controls at least 44 px), set on `<html>` by the
  user's role (`src/theme/`). The library checks are in `DECISIONS.md`.
- `web`: interface languages with Lingui 6 (English source text,
  Ukrainian and Russian PO catalogs in `src/locales/`), macros compiled by
  its native SWC transform; the language is the saved choice, else the
  browser's, else English, and sets `<html lang>`. A language picker in
  the root layout. New gates `i18n-sync` (catalogs match the code) and
  `i18n-missing` (no empty Ukrainian or Russian translation).
- `web`: every text and background token pair at least 4.5:1 (the
  teacher's muted text was 4.3:1 on muted); `destructive` moved inside
  sRGB. The last theme is kept in `localStorage` and set before the first
  render (`student` when nothing is saved), so a student's phone no longer
  shows the compact theme until the role arrives. `data-theme="student"`
  also works on an inner element.
- `web`: the licence notices of `tailwindcss`, `tw-animate-css` and
  `shadcn`, which reach the app only through CSS, are added to
  `/licenses/frontend.txt` by a Vite plugin (`web/cssLicenses.ts`).
- `web`: every page on the design system: shadcn components (new:
  checkbox, radio group, table) and tokens instead of the old CSS, one
  `h1` per page, labels on every control, correct and wrong shown with an
  icon and a word, from 375 to 1440 px. Every interface string in English,
  Ukrainian and Russian (98 messages, card counts as ICU plurals); exam
  content stays as written. The exam preview shows the section in a
  student-themed frame. Same routes, requests and keyboard flows.
- `web`: the borders of fields, checkboxes and radios (`--input`) at
  3.4:1 instead of 1.3:1, so an empty radio can be seen (WCAG 1.4.11).
- `web`: oxlint fails on interface text not wrapped in Lingui
  (`lingui/no-unlocalized-strings` of `eslint-plugin-lingui` as an oxlint
  JS plugin), in JSX text and in attributes a person reads.
- `web`: oxlint's `jsx-a11y` rules, with our components mapped to the
  elements they render. The result of a card is an `<output>`, the
  lesson's student list a `fieldset`; the recordings of listening tests
  carry no captions (they would give the answers away) and the card
  fields keep `autofocus` for the keyboard flows, each a named exception
  with its reason.
- New gate `web-e2e` (`web/e2e/`): Playwright 1.66 with axe-core 4.14 on
  every main page (login, home, cards, exams, exam preview, study topics
  and a card, lessons, the lesson room) for the roles that use it, at 375
  and 1440 px: the page shows its `h1` in the role's theme, has no
  sideways scroll, and axe finds no WCAG 2.2 AA violation. It runs the
  production build under `vite preview` (ports 14173 and 18080, so a dev
  server on 5173 or 8080 keeps running) against the real server on a
  throwaway database of `dev-db`, seeded with two accounts, the made-up
  exam, a deck and a lesson. `mise run web-e2e-setup` installs the browser;
  CI installs it with its Linux libraries. `vite.config.ts` reads the API
  address from `API_TARGET` (8080 by default).
- `web`: the student's flashcards page redesigned (Impeccable's design,
  chosen in a blind trial): a row per topic with its due cards and the date
  it was given ("Given 12 Dec", the year only when not this year's), the
  list scrolling with the page; during a review the topic (the current
  card's own with "All topics") and "Card N of M" above a bar, the card
  holding only the word and the result. `GET /api/cards/due` sends the
  deck's creation time (`deck_created_at`, RFC 3339). Review, timing and
  keyboard flow unchanged.
- `web-e2e` also runs Impeccable's detector (`impeccable` 4.13.16,
  Apache-2.0, pinned exactly) on every main page as rendered, logged in
  as its role, at 375 and 1440 px: each worker's Chromium opens a DevTools
  port and `impeccable detect --cdp` scans the test's page; a finding
  fails as `rule: element (what it saw)`, a scan that cannot run fails
  too. Telemetry off (`DO_NOT_TRACK=1`, `.impeccable/config.json`). The
  blind design trial, the quality check and why its skill is not vendored
  yet are in `DECISIONS.md`.
- Agent tooling: Playwright MCP 0.0.88 and the shadcn MCP (from the CLI
  locked in `web/`) in `.mcp.json`; the official shadcn skill (MIT, with
  its licence, pinned to that CLI instead of `npx shadcn@latest`) and our
  `ui-review` skill (screenshots per role at 375 and 1440 px in English and
  Russian or Ukrainian, checked against `DESIGN.md`, then `web-e2e` and
  `jsx-a11y`); screenshots go to the gitignored `.playwright-mcp/`.

## 2026-12-20 — plan for porting the old version

- `docs/PLAN.md`: the next plan in seven stages (UI foundation, admin with
  every exam, the exam taken alone and graded, AI layer, lesson as a mock
  exam, backups, IQ tests), built on an audit of the old version and on
  research into current learning products and AI-built UI.
- `docs/TRIAL-PLAN.md` removed: the trial is finished, its history is in
  this changelog; the compile-time rule moved to `PLAN.md`.
- `docs/DECISIONS.md`: the owner's decisions for the port; `IDEAS.md`: the
  owner's new ideas (lesson modes, pace reader, reports from students,
  explanations, IQ, Claude Code skills).

## 2026-12-19 — one exe (trial step 6)

- `server`: feature `bundle` for the exe: the Postgres archive inside the
  binary (`postgresql_embedded/bundled`), the built web app served for
  every path no route answers (`rust-embed`), data in
  `%LOCALAPPDATA%\EnglishSchool`, the browser opened at start
  (`webbrowser`). Without the feature nothing changes for development.
- `server`: Postgres pinned to 18.7.0 for every run (`POSTGRESQL_VERSION`
  in `.cargo/config.toml`); each release installed in its own folder.
  Closing the console window on Windows stops the server and Postgres
  cleanly, like Ctrl+C. The exams' files moved with the data directory
  (`.data/assets/` in development, as before).
- `mise run exe` builds `dist/english-school.exe` with licence notices of
  the Rust crates (`cargo-about`, `packaging/`) and npm packages (Vite
  `build.license`) at `/licenses/`; `mise run exe-smoke-test` starts it on
  empty data, crashes it and starts it again. CI does both on Windows and
  keeps the exe as a download.
- `docs`: decisions and library checks in `DECISIONS.md`, the macOS build
  as an idea in `IDEAS.md`, `TRIAL-PLAN.md` status; exe 64 MB, first start
  6 s; edit + build 6.2 s.

## 2026-12-19 — lesson rooms over WebSocket (trial step 5b)

- `server`: `POST /api/lessons` opens a room on a published exam for
  chosen students, with an answer mode (shared or individual) and a
  control mode (teacher or everyone); `GET /api/lessons`,
  `GET /api/lessons/{id}/exam` and the WebSocket
  `GET /api/lessons/{id}/ws` (session, origin and membership checked).
  Rooms in memory send each member a snapshot after every change; a check
  records each student's answers in `answer_events` (`mode = 'lesson'`,
  `exam_item_id`, migration 0005). Students in a room may load the exam's
  files.
- `web`: start a lesson from a published exam's preview, `/lessons` and
  the room `/lessons/$lessonId` with sections, a recording that follows
  the room, answers, Check, and the teacher's controls. The WebSocket
  message types come from orval. The dev proxy forwards WebSockets.
- `docs`: decisions and the `tokio-tungstenite` check in `DECISIONS.md`,
  `TRIAL-PLAN.md` status, lesson ideas in `IDEAS.md`; edit + build 4.3 s.

## 2026-12-19 — Cambridge exams as content (trial step 5a)

- `server`: tables for exams, sections, items and their files;
  `server import-exam <file.json>` imports the previous version's export as
  a draft (answer keys and files checked, all or nothing). Teacher routes:
  list, one exam with its answers, publish (once, the approver recorded),
  and the pictures and recordings with Range support (`tower-http`).
- `web`: `/teacher/exams` and the preview `/teacher/exams/$examId`, section
  by section with the answers and a Publish button; the shared
  `ExamSection` component students will see in the lesson room.
- Tests share one start-up helper (`tests/common/`).
- `docs`: step 5 split into 5a and 5b in `TRIAL-PLAN.md`; decisions and the
  `tower-http` quality check in `DECISIONS.md`; lessons and homework ideas
  in `IDEAS.md`; edit + build 4.1 s.

## 2026-12-18 — flashcards on FSRS (trial step 4)

- `server`: decks (one per topic) given to students, cards typed by the
  teacher, `GET /api/cards/due` (one deck or all) and
  `POST /api/cards/{id}/review`. Every answer is an event in
  `answer_events`; the grade comes from correctness and the time to the
  first correct letter, FSRS-7 (`fsrs` 7.0) schedules the next review.
  Factors in `FLASHCARDS_*` variables. Teacher routes: students, decks,
  new deck, new card.
- `web`: `/cards` for students (topic, typed answer, no visible timer) and
  `/teacher/cards` for teachers (new deck, quick card entry); links on the
  home page by role.
- `docs`: quality data of `fsrs` 7 and the step's choices in
  `DECISIONS.md`, edit + build 3.5 s in `compile-times.md`.

## 2026-12-18 — ideas list

- `docs/IDEAS.md`: the owner's product ideas with a status each (flashcard
  exercise types, learning experiments, speech-to-text answers, cards made
  during and from lessons), kept for public progress reports.

## 2026-12-18 — generated API client (trial step 3)

- `server`: the `/api` routes are built with `utoipa-axum`, each handler
  carries `#[utoipa::path]`, so routes and the OpenAPI 3.1 document come
  from the same code. `server openapi <path>` writes the document.
- `web`: orval generates TanStack Query hooks over `fetch` from
  `web/openapi.json` into `src/api/generated/` (committed, never edited by
  hand). TanStack Router with routes in code: `/login` (form) and `/`
  (logged-in user, logout). The Vite dev server forwards `/api` to the
  server.
- Gate: `api-codegen-check` regenerates both and fails on any difference;
  tasks that read `web/src` wait for it. `mise run api-generate` after a
  handler change.
- `docs/DECISIONS.md`: quality data of the new libraries and a table of
  the fragile parts of the chain with the way out for each.
- pnpm 12 install permissions in `web/pnpm-workspace.yaml`: esbuild's build
  script and react-router's agent skills denied.
- Compile times: only edit + build is measured from now on (5.6 s for
  step 3, target about 10 s); `scripts/compile-times.sh` measures nothing
  else. Clean builds and the gate are no longer measured; the earlier rows
  stay in `docs/compile-times.md`. Trial step 7 becomes this rule.

## 2026-12-18 — login (trial step 2)

- `server`: accounts in a `users` table (migration `0002`), roles `teacher`
  and `student`, Argon2id hashes (`password-auth`); a wrong username takes as
  long as a wrong password.
- Sessions in Postgres (`tower-sessions` with `tower-sessions-sqlx-store`),
  login state by `axum-login`; cookie `HttpOnly`, `SameSite=Lax`, not
  `Secure` yet (plain HTTP on the school network); a session ends after 30
  days without a request; expired sessions are deleted hourly.
- Routes `POST /api/login`, `POST /api/logout`, `GET /api/me` (401 without a
  session).
- `server create-user <username> <teacher|student>`: no sign-up in the UI;
  the password (8+ characters) is read from stdin.
- Integration tests: login, wrong password and unknown user, 401 without a
  session, logout, refused usernames and passwords.
- Embedded Postgres: the free port is found on `127.0.0.1` instead of
  `0.0.0.0`, so Windows Firewall no longer asks about every new test binary;
  `listen_addresses=localhost` is set explicitly.
- `docs/compile-times.md`: row of step 2; edit + build grew from 3.8 to 6.3 s.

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
