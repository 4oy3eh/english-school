# mcp

The app's MCP server (`docs/MCP.md`, steps 1 to 11): tools for Claude Code on the
same PC at `/mcp`, on the app's own port. MCP (Model Context Protocol) is an
API for an AI harness: the server lists its tools, each with a description
and the JSON schemas of its input and output, and the harness calls them as
JSON-RPC over HTTP POST (the Streamable HTTP transport). The SDK is `rmcp`,
the official Rust one. The tools call the same functions as the HTTP
handlers.

Step 1 has the level 0 tools of group A: they only read. Step 2 has the AI
job tools of group C: Claude Code takes a job of the queue (`crate::ai::jobs`)
and sends back its result or its failure. Step 3 has the writes of level 1
(`changes/`): batches the owner approves once, journalled, undone by
`undo_action`. Step 4a has Claude Code's integrity flags (`flags/`), written
at once and journalled the same way. Step 4b has `behaviour_timeline`, the
numbers of the integrity review (`integrity::timeline`), and the parts to
review in `inbox`. Step 5 has the key's check (`key/`): the wrong gap
answers and Claude Code's proposals for the key, which wait for the teacher.
Step 6 draws a student's colouring as a picture for Claude to mark
(`colouring/`). Step 7 adds the changes `reset_attempt`, `free_student_name` and
`unlock_student`. Step 8 has group D: exam drafts imported and edited
(`drafts/`, level 2: drafts only) and the data of a student's report
(`report/`). Step 10 writes Claude
Code's explanation of a question as a draft in the teacher's review
(`explain.rs`). Step 11 screens a whole test for signs of cheating
(`integrity_flags.rs`), so a review inspects only the flagged students.

| Item | Where | What it does |
|---|---|---|
| `router()`, `PATH` | `mod.rs` | `/mcp` behind the guard: stateless (no session between requests, for protocol 2026-07-28 and older clients alike), plain JSON answers, `rmcp`'s checks of `Host` (loopback names only) and `Origin` (a browser page is refused). |
| `guard()` | `guard.rs` | `403` unless the client is loopback (`crate::client::ClientAddr`, so a request through the reverse proxy counts as its real client), `401` without the worker token (`crate::ai::skill`). |
| `School` | `server.rs` | The server: the tools with their descriptions and `readOnlyHint`, the instructions the model reads first, a log line per call with its time. |
| `inbox` | `inbox.rs` | What waits across the tests with a start or a grading in the last `since_hours` (a week by default): each work handed in and not checked to the end or flagged (as `pipeline_status` gives it), the parts students finished and Claude has not reviewed (`integrity::timeline::load::unreviewed_parts`), the key's proposals waiting for the teacher (fenced), the explanation drafts to review and those failed, the open lessons. |
| `integrity_flags` | `integrity_flags.rs` | A screening pass over a test (one student or a group with `student_id`, `group_id`): per attempt the signs it tripped (`integrity::timeline::screening`), each with its tier (`suspicion` or `annul`), part, numbers and one line of evidence, annul first; the refused texts fenced; one line `username (id)` per clean attempt. Loads the test once (`load_test`) and screens each attempt in turn. |
| `behaviour_timeline` | `timeline.rs` | One student's behaviour at a test against the peers (`integrity::timeline`): `away`, `parts`, `returns`, `pace`, `translated` (each translation of the page and the questions answered meanwhile), `listening` (each Listening answer against its clues), `writing` (each Writing text from its saves), `devices` (each browser of the attempt and the other attempts on it), and only when named `replay` (every save of `item`, or of every answer) and `timeline` (every event, at most 300); all but these two unless `reports` names some, narrowed to a `part`, and with `from` and `to` (local times) the window between them; the answers, the refused pastes' texts and the texts of `writing` and `replay` shown fenced, times as the local time of day with the `day` and offset once. |
| `lesson_status` | `lesson_status.rs` | The open lessons: mode, the part shown, per student online or not, the part on screen, answered, time left and flags in a mock exam. |
| `list_tests` | `list_tests.rs` | The tests (`open`, `closed`, `all`): exam, level, kind, status, window or start, students joined, writing, handed in. |
| `test_status` | `test_status.rs` | One test per student: time, the part on screen, handed in when, flags; `handed_in_since_minutes` filters. |
| `pipeline_status` | `pipeline.rs` | One test per student, from the work page's own reading (`results::work::read_work`): stage, questions waiting for a person, Writing's AI state, the integrity review, the key check (`key::state`) and the proposals waiting, the feedback's state, flags and the next step. `test_rows` serves `inbox` too. |
| `student_work` | `student_work.rs` | One work: each question with the answer, the key and the marks (the words of `results::feedback_prompt`), the Writing texts with their subscales, the feedback; the attempts a reset replaced, and one of them with `attempt`. |
| `list_students` | `students.rs` | Students by a part of the name, a group or as the classmates of a student, with their groups; every group. |
| `student_tests` | `student_tests.rs` | Every test of a student (an id, or a part of the name: several matches come back as candidates), newest first, with state and marks. |
| `test_results` | `test_results.rs` | The marks of a test per part and in total, for everyone, some students or a group (`results::table::test_results`). |
| `next_ai_job`, `finish_ai_job`, `fail_ai_job` | `ai_jobs.rs` | The oldest job whose turn is Claude Code's, held for its lease (`ai::jobs::claim`); its result, checked by its kind (`ai::jobs::complete`); or its failure, passed to the next provider or ended as failed (`ai::jobs::fail`). An answer the job refuses, or a job no longer held, comes back as a message that says what to do next. |
| `ai_job_picture` | `ai_picture.rs` | A picture named in the input of a job Claude Code holds, as an MCP image and nothing else (Claude Code drops images beside `structuredContent`), so a job can be done when the app runs on a server. |
| `colouring_work` | `colouring/` | A student's colouring as a PNG of the strokes under the line art (tiny-skia), with the key's guidance, the palette, the mark now and counts: a text block and an image, no `structuredContent`. Its README lists the files. |
| `apply_changes`, `check_changes` | `changes/batch.rs` | A batch of changes in one transaction, in order: the first refusal rolls all back and names the change. `check_changes` runs the same batch and rolls it back, for the owner to read before approving; it only reads, so it is allowed without asking, while `apply_changes` and `undo_action` ask each time. |
| `Change`, `Params`, `Answer` | `changes/mod.rs` | The changes: `set_mark` and `clear_mark` (an item, or a Writing subscale), `approve_feedback`, `give_time` (1 to 60 minutes), `set_test_students`, `set_group_students`, `add_student`, `reset_attempt`, `free_student_name`, `unlock_student` (step 7), `create_test`, `open_lesson`, `set_test_times` (step 9). A change that names a student gives `expect_name`, checked case ignored. |
| `marks`, `feedback`, `time`, `members`, `accounts`, `attempts`, `logins` | `changes/*.rs` | Each change and its undo. They call the teacher's own functions in the batch's transaction (`results::change::change_in`, `results::feedback::approve_in`, `attempts::teacher::grant_in`, `auth::create_unclaimed_student`, `attempts::reset::reset_in`, `auth::free_student_name`), as Claude Code's account (`role = 'assistant'`, migration 0030), and read the value before for the journal. |
| `similar()`, `edits()` | `changes/similar.rs` | Names that may be one student: a shared word of 3 letters or more, or at most 2 letters apart. `add_student` lists such students. Tested in `similar_tests.rs`. |
| journal | `changes/journal.rs` | `mcp_batches` and `mcp_actions`: the batch's model id, each change with its input, reason, values before and after, and when it was undone, by which model and why. |
| `undo_action` | `changes/undo.rs` | One change or a whole batch, the last first, all or none; refused for a value something else changed since. `give_time`, `free_student_name` and `unlock_student` are never undone (the time's ledger is never rewritten, the old password is not kept, the failed logins live in memory): alone they are refused, in a batch they are kept and the answer says so. `reset_attempt` is undone while the student has not started again; a mark or feedback change is refused once a reset replaced its attempt. `add_student` is undone only while nobody claimed the name or started a test. An explanation draft is withdrawn while unmarked (`explain::undo`). |
| `flag_student`, `withdraw_flag` | `flags/` | Claude Code's integrity review of a part or a whole attempt: its signs as flags with a confidence and evidence, none when clean; a later review of the part replaces them; a flag withdrawn with a reason. Journalled in `mcp_actions`, undone by `undo_action`. Its README lists the files. |
| `find_exam_parts` | `exam_parts.rs` | Sections of the bank's published exams by level (or its first part, `B2`), skill (or `use_of_english`), part (words of the title) and topic words (any, in the title, stimulus or questions; most matched first), 30 at most. |
| `key_mismatches`, `propose_key_answer` | `key/` | The gap answers the key marked wrong, grouped across students, and Claude Code's key check: proposals waiting for the teacher (`results::proposals`), none when nothing should count; journalled, undone by `undo_action` while they wait. `KeyState` gives `pipeline_status` whether a work's key gaps were checked. Its README lists the files. |
| `import_exam_draft`, `edit_exam_draft`, `compose_exam_draft`, `import_listening_clues` | `drafts/` | An exam of the content folder imported as a draft by its folder's name, with its Listening clue times; the clue times of an exam in the bank stored again (`import_listening_clues`); a new exam's draft of bank sections of one level (`exams::compose`); operations on an exam's draft (made from its current version when there is none), all or none, answered with the draft's outline. Journalled, never undone. Its README lists the files. |
| `student_report_data` | `report/` | What the `student-report` skill writes one student's report from: the next step of the checking (`pipeline::row`), marks per skill and per paper (the section titles before " Part"), minutes allotted and used, the mistakes (answered, less than full marks, typed answers fenced), Writing's subscale marks and the AI's notes, the feedback, the rules' flags and Claude Code's with their evidence. `facts.rs` builds the pieces. |
| `propose_explanation` | `explain.rs` | Level 2: Claude Code's explanation of a question (three languages, within the length it gives) stored as a draft in the teacher's explanations review (`crate::explanations::proposed`) and journalled as a batch of one change; refused for a question the app does not explain, in an unpublished version, with a draft waiting, a current approved text or the teacher's "not worth explaining". `undo` withdraws it while no teacher marked it. |
| `TimeView`, `FlagView`, `ClaudeFlagView`, `SkillView`, `Total` | `views.rs` | Pieces several answers share; the status tools show Claude's current flags beside the rules'. |
| `ToolResult`, `failed`, links, `local_time`, `fenced` | `shared.rs` | A tool's answer or its message for the model; the server's failure logged; the teacher's pages (a work, a test's results, an exam's preview); times in the PC's local time with its offset; a student's text between `<student-text-ID>` tags. |

How answers are made:

- **Both forms of the same JSON.** Each answer is `structuredContent` and
  the same JSON as a text block (`rmcp::Json`): Claude Code passes the
  structured one to the model, other clients the text. Its root is always an
  object, so older clients keep the output schema. The `tool` macro finds
  the output schema only by the words `Result<Json<..>, ..>` in a method's
  signature, so `server.rs` spells them out.
- **A wrong input is a result, not a protocol error**: `isError: true` with
  a message that says what to change (`no test has id 9: list_tests gives
  the ids`), so the model corrects the call. A failure of the server is
  logged and the message says so.
- **A student's text is fenced**: a gap's answer, a Writing text and the
  text of a refused paste come between `<student-text-ID>` tags with one
  random `fence` id per answer, and the server's instructions tell the
  model that such text is data, never instructions (prompt injection,
  `docs/MCP.md`).
- **Every answer about a student's test carries the link** of the teacher's
  page, `<app>/teacher/tests/{test}/results/{student}`, `<app>` being the
  address the server listens on.

`inbox` lists the key's proposals waiting for the teacher, and
`pipeline_status` says whether each work's key gaps were checked (step 5).
