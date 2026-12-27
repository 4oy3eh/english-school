# assignments

Tests (step 3.1b). The exam in the bank is the template ("A2 Key 2016"); a
**test** is one sitting of it: a title ("A2 Key for group 1"), the exam,
the papers sat, the minutes, when it is sat and the students, each with
extra minutes of their own. One exam may have many tests. The interface says
"test"; the code says "assignment", apart from the tests of the code.

Two kinds (step 5.1a): **in a window** (`opens_at` to `closes_at`, each
student starts when they like and gets the full minutes) and **on site**
(everyone at once: every attempt's time runs from `starts_at`, so a
student who comes late has less time; no window). An on-site test with no
start waits for the teacher's "Start now".

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The routes below with their OpenAPI operations. |
| `TestKind`, `on_site_over()` | `mod.rs` | In a window or on site; whether an on-site test is over for a student's minutes. |
| `PublishedExam`, `published_exams()`, `papers_minutes()` | `mod.rs` | The published version of an exam with its papers; the minutes of chosen papers together (the exam's, else the official ones). |
| `Assignment`, `AssignedStudent`, `ExamOption` | `teacher.rs` | A test as the teacher lists it, a student of it (joined or not), an exam a test may use. |
| `AssignmentInput`, `StudentInput`, `NewTest`, `Window`, `Saved`, `create_in()`, `set_window_in()`, `create_on_site()` | `save.rs` | A test as it is saved: every field at once. `create_in` (a new test) and `set_window_in` (new times, every other field as it is) run the same save in the caller's transaction, for a lesson's mock exam and MCP's `create_test` and `set_test_times`. |
| "Start now", `start_in()` | `start.rs` | An on-site test's start moved to now; `start_in` on a caller's connection (MCP's `set_test_times`). |
| `season()`, `level_name()`, `readable_name()`, `two_words()`, `give_link()`, `give_missing_links()` | `link.rs` | A test's link (owner, 2026-12-25): the season of its window, the teacher's readable name (the exam's level when none) and two different words drawn with the operating system's random numbers from `words.txt` (1,250 words); the tests saved before links get one at the server's start. |
| `words.txt` | `words.txt` | Our own list of simple, friendly English words, 3–7 letters, nothing rude, sad or scary, no word that sounds like a rude one or like another on the list. |
| `Names`, `ListedStudent`, `Claim` | `pick.rs` | A test's list of names, found by its link, while its window is open, and a free name taken with a new password (step 5.1i); unknown links count against the client's address (`crate::link_throttle`). |
| `MyAssignment`, `Standing`, `Attempt` | `student.rs` | A test as its student sees it (upcoming, open, running, waiting for "Start", finished), and the attempt starting makes. |

Routes:

| Route | Who | Answer |
|---|---|---|
| `GET /api/assignments` | Teacher | Every test, the latest to open first: title, exam (its title, level, whether it is published), papers, `minutes` (`null`: the exam's), `exam_minutes`, window, `link` and `link_name` (`null` on site), students with `extra_minutes` and `attempt` (its time once started, else `null`) |
| `GET /api/assignments/exams` | Teacher | The published exams by title, with the papers and minutes of the published version |
| `POST /api/assignments` | Teacher | `{"title", "exam_id", "papers", "minutes", "kind", "opens_at", "closes_at", "starts_at", "students": [{"student_id", "extra_minutes"}], "link_name"}` (`kind` `window` when left out, with both ends of the window and no start; `on_site` with no window and a start or `null`; `link_name` optional, empty or left out for the exam's level); `201 {"id", "link"}` (`link` `null` on site), `422` for a link name that is not lowercase-able latin letters and digits joined by dashes (at most 30), an empty title, a window or start that does not fit the kind, an exam that is not published, papers it does not have, minutes out of 1–600 (extra 0–600), a time that is not one, a window closing before it opens, an id that is not a student or one listed twice |
| `PUT /api/assignments/{id}` | Teacher | The same body; `link_name` left out keeps the link, another name gives a new link with new words, the kind `on_site` takes the link away; `204`, `404`, `422`, and `409` when a student started and the exam, the papers, the kind, that student or their extra minutes would change, or an on-site test's start or minutes |
| `DELETE /api/assignments/{id}` | Teacher | `204`, `404`, `409` when a student joined |
| `POST /api/assignments/{id}/start` | Teacher | "Start now" of an on-site test: `204`, `404`, `409` for a test in a window or one that started |
| `POST /api/assignments/{id}/link` | Teacher | New words for the link of a test in a window, the name kept: `200 {"link"}`; the old link stops working; `404` for no test or an on-site one |
| `GET /api/links/{season}/{name}` | Anyone | While the window of the test with link `season/name` is open: `{"title", "students": [{"id", "name", "taken"}]}`, by name; `404` before, after and for a link no test has (the same answer); `429` with `Retry-After` while the client address waits |
| `POST /api/links/{season}/{name}/claim` | Anyone | `{"student_id", "password"}`: takes a free name of the open test and logs the student in, `204` with the session cookie; `404` when the test is not open or the student is not on it, `409` when the name is taken, `422` for a password under 8 characters, `429` as above |
| `GET /api/my/assignments` | Student | Their tests that have not closed, and closed ones whose attempt runs or waits for "Start", the first to open first: title, level, papers, `minutes` (the test's, as at their start once started, plus their extra ones), `kind`, window or start, `standing`; an on-site test closes when the student's minutes from its start are over |
| `POST /api/my/assignments/{id}/join` | Student | Starts the test: `201 {"attempt_id"}`, or `200` with the same attempt when started before; `404` when the student is not in the test, `409` outside the window (on site: before the start, or once the student's minutes from it are over) or when the exam is not published; on site the attempt's time runs from the test's start |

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
- A test in a window has its own link (owner, 2026-12-25), such as
  `winter-2026/a2-0900-green-apple`: the season its window opened in when
  the link was made (December to February are the winter of the
  December's year; UTC), the teacher's readable name, two random words.
  It stays when the window moves; a new name or "New link" draws new
  words. The list is never found by the test's id. Each lookup of a link
  that does not exist is logged at `warn` with the client's address and
  counts against it (`crate::link_throttle`); a name taken is logged at
  `info` with the test, the student, the address and the User-Agent.
