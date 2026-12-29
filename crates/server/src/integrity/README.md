# integrity

What a student's runner page records during an exam (step 3.4a), kept
append-only and apart from grading, and the rules that turn it into flags
for the teacher (step 3.4b). Nothing that grades reads it (a test checks
`grading/` and the marking files of `results/`), so a flag never changes
a score; the results table only shows the strongest flag beside the
marks. The decisions are in `docs/DECISIONS.md`, "Integrity"; the page's
side in `web/src/runner/` (`recorder.ts`, `behaviour.ts`), the teacher's
in `web/src/results/` (`Behaviour.tsx`).

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The routes below with their OpenAPI operations. |
| `Kind`, `EventInput`, `Batch`, `validate`, `Invalid`, `within_view_budget`, `VIEW_KINDS`, `NOT_FOR_RULES` | `events.rs` | The events a page sends and the checks of a batch: what each kind must carry and nothing else, ids of 8–64 letters, digits and dashes, 1–200 events, times within two days of the page load, a device's screen and pixel ratio in range; which kinds are views (their own budget) and which no rule reads. Tests: `events_tests.rs`. |
| `record_events` | `ingest.rs` | Keeps a batch of the student's own attempt; an event sent again is skipped, moves and opens past their budget too. |
| `RecordedEvent`, `events_of`, `Kinds`, `answer_lengths`, `strongest_flags` | `read.rs` | The events of one attempt or of every attempt of a test, page load by page load (every kind for the teacher, only the kinds the rules read for the flags); the length of each saved answer; the strongest flag of each attempt for the results table. |
| `Severity`, `Finding`, `Flag`, `EventRef`, `evaluate` | `rules.rs` | The rules, pure: the events and the answers' lengths give the flags, strongest first, each with the attempt's own numbers and the events it rests on (at most 40). A second browser, large refused pastes, text that came without typing. Tests: `rules_tests.rs`. |
| `walk`, `tab_switching`, `time_away` | `presence.rs` | Leaving the test and coming back: every leave and every question's first answer, and the two rules built on them. Moves, opens and a device's info are left out of the walk (a test interleaves them and expects the same flags). |
| `Sign`, `Confidence`, `ClaudeFlag`, `current_flags`, `strongest_of_test`, `reviewed_of_test` | `reviews.rs` | Claude Code's reviews (`integrity_reviews`, `review_flags`, migration 0031), written by MCP (`mcp::flags`): the current flags of an attempt or a test (a later review of the same part or of the whole attempt replaces a flag; a withdrawn flag or an undone review counts no more), the strongest per attempt for the results table, the attempts reviewed whole after their time stopped. |
| `timeline::*` | `timeline/` | The behaviour timeline of `docs/MCP.md` step 4b: the numbers of the `integrity-review` skill's `review.py` (leaves, parts, returns, pace, a window, translation, Listening, Writing, saves, devices, every event) for the MCP tool `behaviour_timeline`, and the parts finished and not reviewed for `inbox`; the screening of a whole test for `integrity_flags` (`timeline/screening/`). Its README lists the files. |
| `get_behaviour`, `Behaviour` | `teacher.rs` | The rules' flags, Claude Code's current flags and the events of a student's attempt for the teacher. |

Routes:

| Route | Who | Answer |
|---|---|---|
| `POST /api/my/attempts/{id}/events` | Its student | `{"page", "events": [{"seq", "kind", "page_ms", …}]}`; `204`, also for events kept before and after the time stopped (the page sends what it could not); `404` for another's attempt or an item or a part outside its exam, `413` once the attempt holds 20 000 events other than moves and opens, `422` when an event breaks the rules of its kind; past 8 000 moves and opens those are skipped and the rest kept (`204`) |
| `GET /api/assignments/{id}/students/{student_id}/behaviour` | Teacher | `{"flags": [{"severity", "finding": {"rule", …numbers}, "events": [{"page", "seq"}]}], "claude_flags": [{"id", "section_id", "part", "sign", "confidence", "evidence", "during_test", "model_id", "at"}], "events": […]}`: the flags, strongest first, Claude Code's current flags, and the events of the student's attempt in the order of their page loads, each in the page's order; `404` when not started |

The rules (thresholds from the old version):

| Rule | Severity | When |
|---|---|---|
| `systematic_tab_switching` | strong / medium | at least 5 questions answered and 3 of them first answered within 2 s of coming back; strong at half the answers, medium at a quarter |
| `fast_answer_after_return` | weak | such an answer, not systematic |
| `long_time_away` | strong | away 10 min in all, or 30 % of the time open and 2 min |
| | medium | 2 min, or 10 % and 30 s |
| | weak | 30 s, or one leave of 10 s |
| `device_changed` | medium | a second browser's id among the page loads |
| `large_paste_attempt` | medium | a refused paste of 50 characters or more |
| `text_appeared_without_typing` | strong | per item: 40 characters or more inserted without typing and a quarter of the final answer, or any input a script made |

- **Away** is the page hidden (another tab or app) or the window without
  focus while the page is on screen (another window, owner 2026-12-23);
  the time in another window is also shown apart. A leave ends when both
  are back. A leave still open when its page ends (the tab closed), or
  ended by an answer with no return seen, is dropped.
- **Times** come from each page's clock (`page_ms`). The time the test
  was open is the sum of each page load's first to last event.
- **A question's answer** is its first `answer` event; it is "after a
  return" when the student came back on that page and did not leave
  again before it.

Kinds: `page_load` (with the browser's id kept in its storage; the server
adds the User-Agent), `hidden` and `visible` (the page left and back),
`blur` and `focus` (the window lost focus with the page visible),
`answer` (an item's answer changed), `paste` (text copied inside the test,
allowed; with `input_type` `insertText`, a keyboard's text of 12+ characters
that is on the page or in a field already), `paste_blocked` (a paste or drop from outside, refused), `insert`
(text that came into an item without typing: one input of 12 characters or
more, or any made by a script). Lengths only, never the text, except a
refused paste's: since 2026-12-28 (`0037_refused_paste_text.sql`) a
`paste_blocked` may carry `refused_text`, the text the student tried to
paste, cut by the page to its first 4000 code points (`MAX_REFUSED_TEXT`;
`chars` keeps the whole length). The server refuses it on any other kind,
empty, longer or with a NUL character (`422`), and a check in the table is
the last guard. Teachers read it in the behaviour list; Claude Code reads it
fenced (`behaviour_timeline`, the skill's `review.py`). Since 2026-12-28 a refused keyboard text (one `insertText` of 12
characters or more from outside: the keyboard's clipboard panel, a
dictation committed whole) is a `paste_blocked` with `input_type` and
`scripted`.

How the text of a field arrived (2026-12-28, `0039_input_stats.sql`), read
by no rule: `input_stats` of an item carries `InputStats`, seven counts
since the last such event of its page: inputs of one character (`typed`),
of 2–11 (`words`, `word_chars`), of 12 or more (`phrases`,
`phrase_chars`) and replacements (`replaced`, `replaced_chars`). The
server refuses impossible counts (none at all, a negative one, words of
fewer than 2 or more than 11 characters each, phrases under 12) and keeps
them as one `integer[]` in that order (`InputStats::to_array`). A window of
`behaviour_timeline` leaves them out with the device's info
(`Kind::is_summary`).

Where the student was and on which device (step 3.5b), read by no rule,
only by the teacher's list and the `integrity-review` skill: `part` (a part
on screen, `section_id`; none for the review screen), `open` (a question
opened: a field or button of it took the focus or was pressed, or its gap's
chooser), `device_info` (once per browser: `screen_w` and `screen_h` in CSS
pixels, `dpr_pct` the pixel ratio in percent, and `model` only where the
browser tells it, which needs a secure context: never on the classroom's
plain `http`). Since step 3.5c also `para`: paragraphs `para_from` to
`para_to` (from 0, at most 999) of part `section_id`'s long text stayed in
the middle of the screen once scrolling stopped (the runner's
`web/src/runner/reading.ts`; the paragraphs part at blank lines, or at line
breaks in a text without any). `part`, `open` and `para` are views: their
own budget of 8 000 per attempt, so they can never cause a `413` that loses
a leave.

The browser's translation of the page (2026-12-28), read by no rule, only
by the teacher's list, `behaviour_timeline` (`translated`) and the skill:
`translated` when it starts (`detected_by`: `class`, `lang`, `font`,
`sentinel`, comma separated, each once; `translated_to`, a language tag,
when the translator wrote one into `<html lang>`) and `untranslated` when
it ends (the runner's `web/src/runner/translation.ts`). The app asks every
translator not to translate its pages, so the integrity review annuls the
answers given in between; `docs/DECISIONS.md`, "Page translation".

How it is stored (`0017_integrity_events.sql`, the view kinds and the
device's columns in `0028_behaviour_views.sql`, `para` and its columns in
`0029_paragraph_views.sql`, a refused paste's text in
`0037_refused_paste_text.sql`, the translation kinds and their columns in
`0038_page_translation.sql`, `input_stats` in `0039_input_stats.sql`):

- `integrity_events`: one row per event, unique by attempt, page load and
  the event's number on the page, so a retry or the unsent events of a
  closed page sent again by the next one are kept once. A trigger refuses
  `UPDATE` and `DELETE`.
- `page_ms` is the page's monotonic clock: the gaps between the events of
  one page are exact whatever the network did. A device asleep may not
  count its sleep, which can only make a time away look shorter.
  `received_at` is the server's clock when the batch came.
