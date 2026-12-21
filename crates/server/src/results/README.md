# results

The results of attempts (step 3.3). Step 3.3b: grading an attempt once
its time stopped, and the answer events of domain rule 3. The marking
rules are in `../grading/`; the decisions in `docs/DECISIONS.md`,
"Grading". The teacher's results (3.3c) come here too.

| Item | Where | What it does |
|---|---|---|
| `SatItem`, `Answer`, `ItemMark`, `mark_items` | `marks.rs` | The marks of every item of the papers sat: by the key, or none for what a person marks (writing, colouring, drawing); the optional writing tasks of one part are a B1 "choose one" group and each gets its role. Tests: `marks_tests.rs`. |
| `Moments`, `AnswerEvent`, `answer_events` | `marks.rs` | An event per answer that is not blank, marked by the key, and changed since the last grading: correct only with every mark, response time from the part's first showing (the attempt's start when it was not reported) to the answer's last change, total time to the stop. |
| `grade_if_due` | `job.rs` | Grades an attempt whose time stopped for good, once per stop: a submit at once, a time-up after the 10 s in which saves are still taken. The caller holds the attempt's row (`FOR UPDATE`), so saves wait and a second run sees the stop graded. The submit route calls it before it commits and answers. |
| `sweep`, `sweep_forever`, `SWEEP_EVERY` | `job.rs` | Grades every attempt that is due, each in a transaction of its own (one failure is logged, the rest go on); the server runs it at its start and every minute, so an attempt left when its time ran out is graded without anyone asking. |

How it is stored (migration `0014_grading.sql`):

- `attempt_gradings`: per attempt, the stop of its time that was graded
  (`stopped_ms`, as the time ledger computes it) and when. A later stop is
  another one: after the teacher gave time and the student started again,
  or after the test's close time moved, the attempt is graded again.
- `attempt_marks`: per item of the papers sat, the marks given (`NULL`
  while a person has to mark it: the attempt waits for the teacher, it is
  never left "grading"), the maximum, the reason as a `grading::Note`
  code in JSON, and the role in a "choose one" group. A regrade replaces
  them.
- `answer_events` with `mode = 'exam'` and the `attempt_id`, written once
  per answer and never changed. Writing, colouring and drawing get theirs
  when they are marked (steps 3.3c, 4.2, 7.1).

The sweep reads the time of every attempt each minute: a pure function of
two queries, milliseconds for one school.
