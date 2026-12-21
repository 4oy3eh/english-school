# lessons

Live lesson rooms on Cambridge exams (trial step 5b). A teacher opens a
room on a **published** exam for chosen students; everyone joins over a
WebSocket and sees the same section, hears the recording at the same
place and, after a check, sees the answers. A lesson has no timer.

Two settings, chosen by the teacher:

- **Answer mode** (fixed when the room opens): `shared`, one answer per
  question for the whole room, set by whoever has control; or
  `individual`, every student answers alone (a mock exam) and the room
  checks together.
- **Control** (the teacher changes it at any time): `teacher` only, or
  `everyone`: who may switch sections, play, pause, seek and check.

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The lesson routes with their OpenAPI operations. |
| `ClientMessage`, `ServerMessage` | `messages.rs` | The WebSocket messages (JSON text frames, tagged by `type`); OpenAPI components, so orval generates their TypeScript types. |
| `RoomView` | `messages.rs` | The room as one user sees it: section, recording, checked sections, the answers this user may see, people online. |
| `Rooms` | `room.rs` | The open rooms in memory (in `AppState`); lost on a restart, like the connections. |
| `Room::apply()` | `room.rs` | Applies one message of one user or refuses it with a reason; a check returns the answers to record. |
| open, list, exam | `routes.rs` | `POST /api/lessons`, `GET /api/lessons`, `GET /api/lessons/{id}/exam`. |
| WebSocket | `socket.rs` | `GET /api/lessons/{id}/ws`: checks the session, the `Origin` and the membership, then serves the connection. |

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
- Browsers send cookies with a WebSocket opened by any site, so the
  upgrade also checks that `Origin`, when present, is the server's own
  host (cross-site WebSocket hijacking).
- Students in a room may load its exam (answer key included: the rule
  that keys never reach the client was dropped) and its pictures and
  recordings, until the room ends.
