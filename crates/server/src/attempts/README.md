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
| `StudentSection`, `StudentItem`, `PublicItem`, `student_sections` | `view.rs` | The sections of the test's papers with every item without its key, rubric or marks; single-choice options shuffled per attempt. |
| student routes | `student.rs` | Reading the attempt, saving an answer, the part on screen, submit, "Start" again. |
| "Give time" | `teacher.rs` | Minutes for one student's attempt. |

Routes:

| Route | Who | Answer |
|---|---|---|
| `GET /api/my/attempts/{id}` | Its student | Title, `exam_id`, level, `time`, `section_id` (the part last on screen), `sections` without keys, `answers` with their `revision`; `404` for another's attempt |
| `PUT /api/my/attempts/{id}/answers/{item_id}` | Its student | `{"answer", "revision"}`; `200` with the time, also when a newer revision was saved before (the older one is ignored); `404` for an item outside the test's papers, `409` once the time stopped (10 s of grace after it ran out, none after a submit), `413` over 256 KiB, `422` for a revision below 1 |
| `PUT /api/my/attempts/{id}/section` | Its student | `{"section_id"}`: the part on screen, and the first time each part was shown; `200` with the time, `404`, `409` as above |
| `POST /api/my/attempts/{id}/submit` | Its student | `200` with the time; `409` when it is not running |
| `POST /api/my/attempts/{id}/resume` | Its student | The minutes given after the time stopped run from now: `200` with the time; `409` when none wait |
| `POST /api/assignments/{id}/students/{student_id}/time` | Teacher | `{"minutes"}` 1–600: while the attempt runs its end moves, after it stopped they wait for "Start"; `200` with the time, `404` when the student has not started, `422` |

How it is stored:

- `exam_attempts.minutes` is the test's minutes at the start; the extra
  minutes stay in `assignment_students`, unchangeable once started. The
  close time is the test's, read live: it cuts the test's minutes only.
- `attempt_time_events` is the ledger: grants, resumes and submits at
  `clock_timestamp()`, written with the attempt's row locked
  (`FOR UPDATE`), so their order is the order they happened. A save locks
  the row `FOR SHARE`: saves do not wait for each other, a submit waits
  for the saves under way.
- `attempt_answers` keeps the current answer per item with the client's
  revision; `attempt_sections_seen` the first time each part was shown.
  Domain rule 3's events come from them when the attempt is graded (step
  3.3).
- The time is never stored as a deadline: it is computed from the ledger
  on every read, so an attempt's time ends without any job running.
