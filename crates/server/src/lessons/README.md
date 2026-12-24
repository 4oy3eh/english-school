# lessons

Live lesson rooms on Cambridge exams (trial step 5b). A teacher opens a
room on a **published** exam for chosen students; everyone joins over a
WebSocket and sees the same section, hears the recording at the same
place and, after a check, sees the answers. A lesson answering together
has no timer; a mock exam has the exam's server timer (step 5.1).

Two settings, chosen by the teacher:

- **Answer mode** (fixed when the room opens): `shared`, one answer per
  question for the whole room, set by whoever has control; or
  `individual`, a mock exam: every student sits an **on-site test** of
  the chosen papers alone, as an attempt with the server timer
  (`crate::assignments`, `crate::attempts`), and the room keeps no answers
  of its own. Opening one makes the test, waiting for "Start now"; an
  on-site test planned in Tests opens its room with
  `POST /api/assignments/{id}/lesson`. The room's exam has the sections of
  the test's papers only.
- **Pace** of a mock exam (the teacher changes it at any time):
  `student`, each student moves freely; `teacher`, every student answers
  only in the part the teacher shows (`go_to`); the attempt routes refuse
  other parts with `423`.
- **Listening of a mock exam** (step 5.1c): one speaker at the teacher.
  The room keeps the tracks of the Listening paper and where each stands;
  the teacher's player reports with `track` messages and the rules of the
  exam (`crate::attempts::listening`) decide, as for a student's player
  in a test. Every snapshot carries the tracks, so students see which
  recording plays. The room's shared `play`/`pause`/`seek` are refused in
  a mock exam, and so is a student's own track report on site.
- **Control** (the teacher changes it at any time): `teacher` only, or
  `everyone`: who may switch sections, play, pause, seek and check.

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The lesson routes with their OpenAPI operations. |
| `ClientMessage`, `ServerMessage` | `messages.rs` | The WebSocket messages (JSON text frames, tagged by `type`); OpenAPI components, so orval generates their TypeScript types. |
| `RoomView` | `messages.rs` | The room as one user sees it: section, recording, checked sections, the shared answers, people online; for a mock exam its test, its pace, and for the teacher a `StudentProgress` row per student. |
| `progress()` | `progress.rs` | Where each student of a mock exam stands: the attempt's time, the part on screen, the questions answered per part; and how long until the earliest deadline. |
| `Rooms` | `room.rs` | The open rooms in memory (in `AppState`); lost on a restart, like the connections. A test has one room at most: `of_test`, `test_changed` (the attempt routes tell the room), `paced_section` (where a teacher-paced mock exam takes answers). |
| `Room::apply()` | `room.rs` | Applies one message of one user or refuses it with a reason (`refusal_of`: who may send it in which room); a check returns the answers to record; `track` moves a mock exam's recording. |
| open, list, exam | `routes.rs` | `POST /api/lessons` (a mock exam also takes `papers`, `minutes`, `pace`), `POST /api/assignments/{id}/lesson`, `GET /api/lessons`, `GET /api/lessons/{id}/exam`. |
| WebSocket | `socket.rs` | `GET /api/lessons/{id}/ws`: checks the session, the `Origin` and the membership, then serves the connection. The teacher of a mock exam gets the progress read at most twice a second (`Pacer`) and again just after the earliest deadline. |

How a room works:

- After every change the room announces it on a `tokio::sync::broadcast`
  channel and each connection sends its user a full snapshot. A client
  that connects or reconnects gets the same snapshot first, so it needs no
  history; a slow client skips to the newest snapshot.
- The recording's position is kept as "position at a moment" plus
  playing; a snapshot carries the position when it is made, so clients
  need no clock in common. Sections with the same recording share it; a
  section with another recording starts it stopped at 0.
- A check reveals the current section's answers and records every
  student's answer in `answer_events` (`mode = 'lesson'`, `exam_item_id`,
  correct or not, no FSRS grade). An answer is correct when it earns every
  mark by the exam's grading rules (`crate::grading`), the same as in an
  exam. `response_ms` runs from the section
  first being shown in the room to the last change of the answer,
  `total_ms` to the check. If the insert fails, the section opens again
  and the client is told. A checked section's answers cannot change. In a
  shared room an answer set by the teacher is not a student's answer and
  is not recorded.
- A mock exam is checked together (step 5.1g): the teacher's check is
  taken once every attempt of the test is finished (`all_finished` in
  `progress.rs`) and records nothing more, since the answers are the
  attempts'. Each view then carries the attempts' answers to the checked
  parts (`review_answers`, marked by `Room::reviewed`): everyone's for the
  teacher, a student's own for the student. A student of a mock exam gets
  the lesson's exam with the items of checked parts only
  (`Room::exam_for`), so no key reaches them during the test, and nobody
  joins the test after a check.
- Browsers send cookies with a WebSocket opened by any site, so the
  upgrade also checks that `Origin`, when present, is the server's own
  host (cross-site WebSocket hijacking).
- Students in a room may load its exam (answer key included: the rule
  that keys never reach the client was dropped) and its pictures and
  recordings, until the room ends.
