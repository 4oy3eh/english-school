# assignments

Tests (step 3.1b). The exam in the bank is the template ("A2 Key 2016"); a
**test** is one sitting of it: a title ("A2 Key for group 1"), the exam,
the papers sat, the minutes, a window of time and the students, each with
extra minutes of their own. One exam may have many tests. The interface says
"test"; the code says "assignment", apart from the tests of the code.

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The routes below with their OpenAPI operations. |
| `PublishedExam`, `published_exams()`, `papers_minutes()` | `mod.rs` | The published version of an exam with its papers; the minutes of chosen papers together (the exam's, else the official ones). |
| `Assignment`, `AssignedStudent`, `ExamOption` | `teacher.rs` | A test as the teacher lists it, a student of it (joined or not), an exam a test may use. |
| `AssignmentInput`, `StudentInput` | `save.rs` | A test as it is saved: every field at once. |
| `MyAssignment`, `Standing`, `Attempt` | `student.rs` | A test as its student sees it (upcoming, open, running, waiting for "Start", finished), and the attempt starting makes. |

Routes:

| Route | Who | Answer |
|---|---|---|
| `GET /api/assignments` | Teacher | Every test, the latest to open first: title, exam (its title, level, whether it is published), papers, `minutes` (`null`: the exam's), `exam_minutes`, window, students with `extra_minutes` and `attempt` (its time once started, else `null`) |
| `GET /api/assignments/exams` | Teacher | The published exams by title, with the papers and minutes of the published version |
| `POST /api/assignments` | Teacher | `{"title", "exam_id", "papers", "minutes", "opens_at", "closes_at", "students": [{"student_id", "extra_minutes"}]}`; `201 {"id"}`, `422` for an empty title, an exam that is not published, papers it does not have, minutes out of 1–600 (extra 0–600), a time that is not one, a window closing before it opens, an id that is not a student or one listed twice |
| `PUT /api/assignments/{id}` | Teacher | The same body; `204`, `404`, `422`, and `409` when a student started and the exam, the papers, that student or their extra minutes would change |
| `DELETE /api/assignments/{id}` | Teacher | `204`, `404`, `409` when a student joined |
| `GET /api/my/assignments` | Student | Their tests that have not closed, and closed ones whose attempt runs or waits for "Start", the first to open first: title, level, papers, `minutes` (the test's, as at their start once started, plus their extra ones), window, `standing` |
| `POST /api/my/assignments/{id}/join` | Student | Starts the test: `201 {"attempt_id"}`, or `200` with the same attempt when started before; `404` when the student is not in the test, `409` outside the window or when the exam is not published |

- Groups are not stored in a test (owner, 2026-12-21): the teacher finds
  the students by level and group, and the test keeps the students chosen.
  A student who joins a group later does not get its earlier tests.
- A test is sat on the exam's published version: only a published exam is
  chosen, and joining makes the attempt (`exam_attempts`) on the version
  published at that moment, which it keeps.
- Once a student joined, the exam and the papers stay, that student stays
  with their extra minutes, and the test is not deleted; the title,
  minutes, window, other students and their extra minutes still change. The foreign keys refuse the rest, so a
  change made at the same time as a join cannot slip past the check.
- An exam a test uses is not deleted (`409`, the foreign key); unpublishing
  it hides the test from students who did not join and refuses joining.
- Times cross the API as RFC 3339 text in UTC; Postgres parses what comes
  in (`$1::text::timestamptz`), and a malformed one is a `422`.
- The attempt's time, answers and "Give time" are in `crate::attempts`.
  Starting keeps the test's minutes of that moment on the attempt, so a
  later change of the test's minutes reaches only students who have not
  started; a started student's extra minutes no longer change (the
  teacher gives time instead).
