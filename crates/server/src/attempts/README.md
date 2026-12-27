# attempts

A student's attempt at a test (step 3.2): its time, its answers and the
exam it is sat on, without keys. The attempt is made when the student
starts the test (`POST /api/my/assignments/{id}/join`, in `assignments`).
The rules are in `docs/DECISIONS.md`, "Exam runner".

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The routes below with their OpenAPI operations. |
| `Plan`, `Event`, `Time`, `Ending`, `time_at`, `SAVE_GRACE_MS` | `time.rs` | The timer as one pure function: what the attempt got at its start and the changes after it, read at a given moment. Tests: `time_tests.rs`. |
| `AttemptTime`, `rfc3339` | `time.rs` | The time as the API gives it: running (deadline and milliseconds left), waiting (minutes given) or finished (submitted or time up). |
| `times`, `Attempts`, `locked_time`, `record`, `Change` | `ledger.rs` | The time of chosen attempts at the database's clock; one attempt's with its row locked; a grant, resume or submit written to the ledger. |
| `Track`, `tracks`, `Phase`, `Progress`, `Turn`, `PlayerEvent`, `Refusal`, `apply` | `listening.rs` | Listening as a pure state machine (step 3.2c): which parts of the Listening paper share a recording, and what a player's start, resume, progress, end, stop or load error does to a track. Tests: `listening_tests.rs`. |
| `TrackView`, `track_views`, `sat_tracks`, `attempt_tracks`, the track route | `tracks.rs` | The tracks' progress in `attempt_tracks` and the route the student's player reports to. |
| `StudentSection`, `StudentItem`, `PublicItem`, `student_sections` | `view.rs` | The sections of the test's papers with every item without its key, rubric or marks; single-choice options shuffled per attempt. |
| `Splice`, `diff`, `apply` | `splice.rs` | One answer against the one before it as a single splice in Unicode code points (step 3.5a), so Python replays it with `str` slicing. Tests: `splice_tests.rs`. |
| `store_answer` | `answers.rs` | An answer stored with its revision unless a newer one is, and its change logged in `answer_revisions`, in the same transaction. |
| student routes | `student.rs` | Reading the attempt, saving an answer, the part on screen, submit, "Start" again. |
| "Give time" | `teacher.rs` | Minutes for one student's attempt. |
| `Reset`, `reset_in`, `Restore`, `restore_in`, the reset route | `reset.rs` | A student starts again (step 7 of `docs/MCP.md`): the current attempt is marked replaced, never deleted, and the next join makes a new empty one; `restore_in` puts a replaced attempt back while no new one exists (`undo_action`). |
| "Stop the exam", `stop_in()` | `stop.rs` | Every running attempt of an on-site test handed in and graded, and the test closed: nobody joins after it. `stop_in` does it all in a caller's transaction (MCP's `set_test_times`). |

Routes:

| Route | Who | Answer |
|---|---|---|
| `GET /api/my/attempts/{id}` | Its student | Title, `exam_id`, level, `time`, `section_id` (the part last on screen), `sections` without keys, `answers` with their `revision`, `tracks` (the Listening paper's recordings with the student's progress; empty on site), `on_site` (its recordings play from the teacher's speaker); `404` for another's attempt |
| `PUT /api/my/attempts/{id}/answers/{item_id}` | Its student | `{"answer", "revision"}`; `200` with the time, also when a newer revision was saved before (the older one is ignored); `404` for an item outside the test's papers, `423` for an item outside the part a teacher-paced mock exam shows (step 5.1b), `409` once the time stopped (10 s of grace after it ran out, none after a submit), `413` over 256 KiB, `422` for a revision below 1 |
| `PUT /api/my/attempts/{id}/section` | Its student | `{"section_id"}`: the part on screen, and the first time each part was shown; `200` with the time, `404`, `409` as above |
| `POST /api/my/attempts/{id}/submit` | Its student | `200` with the time, once the attempt is graded (`../results/`); `409` when it is not running |
| `POST /api/my/attempts/{id}/tracks/{section_id}` | Its student | The player's report on the track starting at that part: `{"action": "start"}`, `resume`, `ended`, or `progress`, `stopped`, `error` with `position_ms`; `200` with every track, also for a late report that changes nothing; `404` when no track starts there, `409` when the time stopped or the rules refuse it (not its turn, no plays left, a start during a play), `422` for a position outside 0–24 h. On site (step 5.1c) every report is `409`: the recordings play from the teacher's screen |
| `POST /api/my/attempts/{id}/resume` | Its student | The minutes given after the time stopped run from now: `200` with the time; `409` when none wait |
| `POST /api/assignments/{id}/stop` | Teacher | "Stop the exam" of an on-site test that started: `200 {"handed_in"}`, the attempts whose time ran, each handed in and graded as by its student; the test closes (`stopped_at`), so nobody joins after it, and the room's snapshots say `stopped`; `404`, `409` for a test in a window or one not started |
| `POST /api/assignments/{id}/students/{student_id}/reset` | Teacher | `204`: the attempt is replaced, and the student starts a new empty one from their list of tests; `404` when the student has not started, `409` when the student could not start again now (the window is not open, on site the test is stopped or the student's time from its start is over, the exam is not published) or while the test's mock exam is checked together |
| `POST /api/assignments/{id}/students/{student_id}/time` | Teacher | `{"minutes"}` 1–600: while the attempt runs its end moves, after it stopped they wait for "Start"; `200` with the time, `404` when the student has not started, `409` while the test's mock exam is checked together (its answers are on screen), `422` |

A change of an attempt (a save, the part shown, a submit, a resume,
"Give time", "Stop the exam") tells the room of its test, if one is open,
so the teacher's live screen reads the progress again (`crate::lessons`).

How it is stored:

- `exam_attempts.minutes` is the test's minutes at the start; the extra
  minutes stay in `assignment_students`, unchangeable once started. The
  close time is the test's, read live: it cuts the test's minutes only.
  An on-site test has none, and its attempts' `started_at` is the test's
  start (step 5.1a), so everyone's time runs from the same moment.
- `attempt_time_events` is the ledger: grants, resumes and submits at
  `clock_timestamp()`, written with the attempt's row locked
  (`FOR UPDATE`), so their order is the order they happened. A save locks
  the row `FOR SHARE`: saves do not wait for each other, a submit waits
  for the saves under way.
- `attempt_answers` keeps the current answer per item with the client's
  revision; `attempt_sections_seen` the first time each part was shown.
  Domain rule 3's events come from them when the attempt is graded
  (`../results/`).
- `answer_revisions` (step 3.5a) keeps every save of an answer as one
  splice from the one before: `pos` and `del` in code points, `ins` the
  text put there; replayed in revision order from "" it gives the
  answer. A save locks the answer's row (`FOR UPDATE`), so two saves of
  one item log in order; a save with a revision not above the stored one
  changes nothing and adds no row, nor does an unchanged text. An
  attempt's log stops at 20 000 rows or 4 MB of inserted text (the
  answer still saves; a warning is logged). It is append-only: the
  trigger lets through only `delete_answer_revisions(started_before)`,
  which deletes whole attempts for a retention period not yet set. It is
  for the integrity review; grading never reads it.
- `attempt_tracks` keeps, per track, the plays started, where the player
  stands, how far the play got and the load errors in a row; no row is a
  track never started. Written with the attempt's row locked, like a
  submit. A track is named by the part that starts it.
- `exam_attempts.replaced_at` and `replaced_by` (step 7 of `docs/MCP.md`)
  mark an attempt a reset replaced. At most one attempt per student and
  test is current (`replaced_at IS NULL`, a partial unique index); every
  reader of "the attempt of a student at a test" reads the current one. A
  replaced attempt keeps everything: its student's routes answer `404` to
  a read and `409` to a write (the open page stops and reads again), it is
  marked by the key when its time stops (its answer events are recorded)
  but no AI job is queued for it, and it is not a peer in the rules'
  flags.
- The time is never stored as a deadline: it is computed from the ledger
  on every read, so an attempt's time ends without any job running.

The listening rules (`listening.rs`): a track opens once the tracks before
it ended or were skipped (an unlocked one: once started), and its start
closes them; a locked track starts at most `plays` times, with no pause; a
play stopped by the browser or a reload resumes where it stopped without
spending a play; the second load error in a row skips the track.
