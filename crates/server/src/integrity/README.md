# integrity

What a student's runner page records during an exam (step 3.4a), kept
append-only and apart from grading: nothing in `results/` or `grading/`
reads it, so a flag never changes a score. The rules that turn the events
into flags for the teacher are step 3.4b. The decisions are in
`docs/DECISIONS.md`, "Integrity"; the page's side in `web/src/runner/`
(`recorder.ts`, `behaviour.ts`).

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The routes below with their OpenAPI operations. |
| `Kind`, `EventInput`, `Batch`, `validate`, `Invalid` | `events.rs` | The events a page sends and the checks of a batch: what each kind must carry and nothing else, ids of 8–64 letters, digits and dashes, 1–200 events, times within two days of the page load. Tests: `events_tests.rs`. |
| `record_events` | `ingest.rs` | Keeps a batch of the student's own attempt; an event sent again is skipped. |
| `list_events`, `RecordedEvent` | `teacher.rs` | The events of a student's attempt for the teacher, page load by page load. |

Routes:

| Route | Who | Answer |
|---|---|---|
| `POST /api/my/attempts/{id}/events` | Its student | `{"page", "events": [{"seq", "kind", "page_ms", …}]}`; `204`, also for events kept before and after the time stopped (the page sends what it could not); `404` for another's attempt or an item outside its exam, `413` once the attempt holds 20 000 events, `422` when an event breaks the rules of its kind |
| `GET /api/assignments/{id}/students/{student_id}/events` | Teacher | The events of the student's attempt at the test in the order of their page loads, each in the page's order; `404` when not started |

Kinds: `page_load` (with the browser's id kept in its storage; the server
adds the User-Agent), `hidden` and `visible` (the page left and back),
`blur` and `focus` (the window lost focus with the page visible),
`answer` (an item's answer changed), `paste` (text copied inside the test,
allowed), `paste_blocked` (a paste or drop from outside, refused), `insert`
(text that came into an item without typing: one input of 12 characters or
more, or any made by a script). Lengths only, never the text.

How it is stored (`0017_integrity_events.sql`):

- `integrity_events`: one row per event, unique by attempt, page load and
  the event's number on the page, so a retry or the unsent events of a
  closed page sent again by the next one are kept once. A trigger refuses
  `UPDATE` and `DELETE`.
- `page_ms` is the page's monotonic clock: the gaps between the events of
  one page are exact whatever the network did. A device asleep may not
  count its sleep, which can only make a time away look shorter.
  `received_at` is the server's clock when the batch came.
