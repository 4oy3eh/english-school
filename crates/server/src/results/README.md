# results

The results of attempts (step 3.3). Step 3.3b: grading an attempt once
its time stopped, and the answer events of domain rule 3. Step 3.3c: the
teacher's results, marks by hand, the "choose one" switch and the CSV.
Step 3.3c2: "Add this answer to the key". Step 3.3d: the marks by skill and
the approximate Cambridge English Scale score of a work, for its page and
the report to print. Step 4.2a: writing marked by AI on the Cambridge
scale of its level, the teacher's marks per subscale. Step 4.2b: the
feedback by skill on a work, written by AI and approved by the teacher.
Step 5 of `docs/MCP.md`: the key's proposals from Claude Code, approved
or rejected by the teacher. The marking rules are in `../grading/`; the decisions in
`docs/DECISIONS.md`, "Grading".

| Item                                                                       | Where       | What it does                                                                                                                                                                                                                                                                                                                                                                                      |
| -------------------------------------------------------------------------- | ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `SatItem`, `Answer`, `Teacher`, `ItemMark`, `mark_items`                   | `marks.rs`  | The marks of every item of the papers sat: the teacher's when set, else the key's, else 0 when blank, else the sum of a scaled writing task's subscales once each has a mark, else none for what a person marks (writing, colouring, drawing); the optional writing tasks of one part are a B1 "choose one" group and each gets its role, the task the teacher picked counting. Tests: `marks_tests.rs`.                                                                       |
| `Moments`, `LastEvent`, `AnswerEvent`, `answer_events`                     | `marks.rs`  | An event per answer that is not blank and has marks, when it changed since the last grading or has no event yet: correct only with every mark, response time from the part's first showing (the attempt's start when it was not reported) to the answer's last change, total time to the stop. An unchanged answer whose marks turned it right or wrong gets an event that replaces its last one. |
| `grade_if_due`                                                             | `job.rs`    | Grades an attempt whose time stopped for good, once per stop: a submit at once, a time-up after the 10 s in which saves are still taken. The caller holds the attempt's row (`FOR UPDATE`), so saves wait and a second run sees the stop graded. The submit route calls it before it commits and answers.                                                                                         |
| `mark`                                                                     | `job.rs`    | Marks an attempt by the key and the teacher's decisions, replaces its marks and writes its new events; the grading and every change of the teacher call it. A grading first drops the teacher's marks whose answer changed.                                                                                                                                                                       |
| `sweep`, `sweep_forever`, `SWEEP_EVERY`                                    | `job.rs`    | Grades every attempt that is due, each in a transaction of its own (one failure is logged, the rest go on); the server runs it at its start and every minute, so an attempt left when its time ran out is graded without anyone asking.                                                                                                                                                           |
| `list_results`, `test_results`, `StudentResult`, `WorkState`, `SkillMarks` | `table.rs`  | `GET /api/assignments/{id}/results`: every student of a test by username, where the work stands (`not_started`, `answering`, `waiting`, `marked`), the marks that count by skill in exam order and how many items wait, per skill and in all, and the strongest integrity flag (`flag`, never part of the marks). Runs the sweep first, so a time-up just now has its marks.                                                                                                                |
| `results_csv`, `csv_of`                                                    | `csv.rs`    | `GET /api/assignments/{id}/results.csv`: the same rows as CSV, every field quoted, a field a spreadsheet would run as a formula written as text.                                                                                                                                                                                                                                                  |
| `get_work`, `read_work`, `Work`, `WorkMark`, `Choice`, `skills_of`         | `work.rs`   | `GET /api/assignments/{id}/students/{student_id}/work`: the sections of the papers sat with their keys, the answers, the marks, the marks that count by skill (`skills_of`) and the Cambridge scale (only when marked at the time's last stop).                                                                                                                                                  |
| `estimate`, `Scale`, `SkillScale`, `ScaleStanding`, `ScaleOverall`, `Cefr` | `scale.rs`  | The approximate Cambridge English Scale score of a work at A2 Key to C2 Proficiency, by Cambridge's tables for practice tests (ENG/36303/V1/NOV23): per skill a score and CEFR level, "below" the lowest score reported, or "waiting" for marks; the overall the rounded mean once every skill of the exam has a score. A test's other full marks are compared by proportion. Tests: `scale_tests.rs`. |
| `set_mark`, `clear_mark`, `pick_task`                                      | `change.rs` | `PUT`/`DELETE …/students/{student_id}/marks/{item_id}` (marks 0 to the maximum; back to the key's, refused for an item the key does not mark) and `PUT …/choices/{item_id}` (a written task of a group counts). Each holds the attempt's row, is refused with `409` while the student answers, and marks the attempt again; the answer is the work.                                               |
| `set_subscale`, `clear_subscale`, `ask_ai` | `change.rs` | `PUT`/`DELETE …/marks/{item_id}/subscales/{name}` (`{"mark"}`, 0 to the subscale's top; back to the AI's) and `POST …/marks/{item_id}/ai` (a new job once the last one for this text failed). Held, refused and answered like the routes above; `PUT …/marks/{item_id}` is refused (`422`) for a task marked by subscales. |
| `totals`, `queue`, `check_result`, `on_done`, `writing_work`, `WritingWork`, `AiState` | `writing.rs` | Writing marked by AI (step 4.2a). `mark` calls `totals`: it queues a `writing.grade` job for each written text of a scaled task that has none for its revision (the prompt and the section's pictures in its input), then sums each text's subscales, the teacher's over the AI's. `check_result` checks a job's result against the scale (`../ai/kinds.rs`); `on_done` marks the attempt again once its time stopped. `writing_work` gives the work page each text's AI state, model, feedback, error and subscales. Tests: `tests/writing.rs`. |
| `Basis`, `basis`, `prompt`, `check`, `Feedback`, `SkillFeedback`, `KIND` | `feedback_prompt.rs` | The feedback by skill (step 4.2b) as pure functions: what the AI is shown of a work once every question that counts has its marks (per skill the marks, each question with the answer, the key and the marks, the writing's subscales; a choice's options, answer and key by their words, never their letters, since each student sees the options in an order of their own; none for the reasoning test), the prompt of an `attempt.feedback` job (the results fenced; about the tasks, never the person; a pattern only over three or more questions; "no weakness" allowed; an option named by its words, never by a letter or its place: `OPTIONS_RULE`, which the explanations' prompt shares) and the check of a result or of the teacher's text (every skill once in order, 1 to 1000 characters each). Tests: `feedback_tests.rs`. |
| `queue_first`, `check_result`, `feedback_work`, `FeedbackWork`, `approve_feedback`, `ask_feedback` | `feedback.rs` | `mark` calls `queue_first`: the first job of a work once every mark is in, in the school's language, with its basis. `feedback_work` gives the work page and the report where the last job stands, its text, whether it is stale (the work's basis differs from the job's) and the approved text while it holds. `PUT …/students/{student_id}/feedback` approves the teacher's text (`422` without a done job that holds, or for a text that does not pass `check`); `POST …/feedback/ai` asks again after a failure, once stale, or when none was asked (`422` otherwise). Both hold the attempt's row and are refused with `409` while the student answers. Tests: `tests/feedback.rs`. |
| `add_to_key`, `KeyAdded`, `KeyRefusal` | `to_key.rs` | `POST …/students/{student_id}/marks/{item_id}/key`: a gap's answer the key gave less than every mark joins the right answers of the question's copy in the exam's draft (made when there is none; out of the rejected and partial ones too), and the draft is published at once. The answer counts by a mark set by hand for this student and every other student of the test with the same answer (case and spaces aside) that the key marked down and the teacher did not mark. Locks the exam and the draft before the attempts. `422` with a code when refused (not a gap or right already, the question not in the draft, the draft's problems), and nothing changes; a key that has the answer already makes no new version. `add_in` does it in the caller's transaction, for the key's proposals. |
| `list_key_proposals`, `approve_key_proposal`, `reject_key_proposal`, `KeyProposal`, `ProposalApproved`, `ProposalRefusal` | `proposals.rs` | The answers Claude Code proposed for the key (`propose_key_answer`, step 5 of `docs/MCP.md`): `GET …/{id}/key-proposals` (those waiting, with the question, the key, Claude's reason and how many students gave the answer), `POST …/key-proposals/{proposal_id}/approve` (in one transaction, `to_key::add_in` for a student of the test who gave it, each tried in a savepoint, then the proposal approved; `422` with a code when refused, and it keeps waiting) and `…/reject`. `wrong_gaps`, `proposals_of`, `lines_of`, `given_wrong` serve the MCP tools. |

How it is stored (migrations `0014_grading.sql`, `0015_teacher_marks.sql`,
`0019_writing_ai.sql`, `0020_feedback.sql`;
`0016_item_lineage.sql` for the exam's side):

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
  per answer and never changed; `replaces` names the event a teacher's
  mark corrected. Writing, colouring and drawing get theirs when they are
  marked (steps 3.3c, 4.2, 7.1).
- `mark_overrides`: a mark the teacher set, with the `revision` of the
  answer it was set for; a regrade keeps it while the answer is the same.
  `attempt_marks.awarded` is what counts, `by_key` what the key gave.
- `choice_picks`: the task of a "choose one" group the teacher chose,
  per attempt and section.
- `writing_jobs`: the `writing.grade` job of a text, per attempt, item and
  answer revision, and the teacher who asked again (`NULL` for the
  grading's own). The AI's marks stay in the job's result, never
  overwritten.
- `criterion_overrides`: a subscale mark the teacher set, with the answer
  revision it was set for; a grading drops it when the text changed.
- `feedback_jobs`: the `attempt.feedback` job of a work, with what the AI
  was shown (`basis`), its language and the teacher who asked again.
  `feedback_approvals`: the text the teacher approved, per attempt, with
  the job it was approved from (migration `0020_feedback.sql`).

The sweep reads the time of every attempt each minute: a pure function of
two queries, milliseconds for one school.
