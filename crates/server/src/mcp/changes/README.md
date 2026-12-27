# mcp/changes

Claude Code's writes through MCP (`docs/MCP.md`, steps 3 and 9): `check_changes`,
`apply_changes` and `undo_action`. A batch runs in one transaction and is
committed whole or rolled back whole. Every change is journalled with the
values before it, and is made as Claude Code's own account (`role =
'assistant'`).

| Item | Where | What it does |
|---|---|---|
| `Params`, `Change`, `Answer`, `Done` | `mod.rs` | The input of a batch, the ten changes and the answer. |
| `apply()`, `check()` | `batch.rs` | Checks the batch, makes each change in order, journals it; commits, or rolls back for `check_changes`. Tells the lesson rooms of the tests that got minutes once committed, and does what each change left for the app's memory (`AfterCommit`: a room opened, a stop told to its room, the failed logins of a student unlocked or freed forgotten); a batch only checked does none of it. |
| `Context`, `Outcome`, `AfterCommit`, `checked_name()`, `journalled_attempt()` | `outcome.rs` | What a change runs with and returns, and what it leaves for after the commit; the check of a student's id against `expect_name`; the attempt a journalled change was made on, refused once a reset replaced it. |
| `new_batch()`, `record()`, `actions()`, `mark_undone()` | `journal.rs` | `mcp_batches` and `mcp_actions`; the flags' writes (`mcp::flags`) are journalled here too, a batch of one change each. |
| `set()`, `clear()`, `undo()` | `marks.rs` | `set_mark` and `clear_mark` through `results::change::change_in`; the attempt is journalled in `after`. |
| `approve()`, `undo()` | `feedback.rs` | `approve_feedback` through `results::feedback::approve_in`. |
| `reset()`, `undo()` | `attempts.rs` | `reset_attempt` through `attempts::reset::reset_in`: the attempt marked replaced, never deleted; the undo makes it current again while the student has not started a new one. |
| `free()`, `unlock()` | `logins.rs` | `free_student_name` through `auth::free_student_name` and `unlock_student`; never undone, and no password passes through them. |
| `give()` | `time.rs` | `give_time` through `attempts::teacher::grant_in`, at most 60 minutes; never undone. |
| `Roster`, `of_test()`, `of_group()`, `undo()` | `members.rs` | The students of a test or a group; a student who joined a test stays. |
| `add()`, `undo()` | `accounts.rs` | `add_student`; the undo deletes the account while nobody claimed it. |
| `students()`, `published()`, `chosen_papers()` | `roster.rs` | What `create_test` and `open_lesson` share: the students named and a group's students now, the exam's published version, the papers (all when none is given). |
| `create()`, `undo()` | `tests.rs` | `create_test` through `assignments::create_in`, as Claude Code's account; times local (`shared::parse_local`); the undo deletes the test while nobody joined and no room runs on it. |
| `open()` | `lessons.rs` | `open_lesson`: a mock exam's on-site test made in the batch, the room (run by a teacher account) opened after the commit; never undone. |
| `set()`, `undo()` | `times.rs` | `set_test_times`: a window's times through `assignments::set_window_in`, an on-site start (`assignments::start_in`) or stop (`attempts::stop_in`); says how many are writing now. The undo puts a window's times back while unchanged, a start back while nobody joined; a stop is never undone. |
| `similar()`, `edits()` | `similar.rs` | Names that may be one student; tested in `similar_tests.rs`. |
| `run()`, `UndoParams`, `UndoAnswer` | `undo.rs` | One change or a batch put back, the last first, all or none; a flag's write goes to `mcp::flags::undo`. |
