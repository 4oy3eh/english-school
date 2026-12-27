# mcp/changes

Claude Code's writes through MCP (`docs/MCP.md`, step 3): `check_changes`,
`apply_changes` and `undo_action`. A batch runs in one transaction and is
committed whole or rolled back whole. Every change is journalled with the
values before it, and is made as Claude Code's own account (`role =
'assistant'`).

| Item | Where | What it does |
|---|---|---|
| `Params`, `Change`, `Answer`, `Done` | `mod.rs` | The input of a batch, the seven changes and the answer. |
| `apply()`, `check()` | `batch.rs` | Checks the batch, makes each change in order, journals it; commits, or rolls back for `check_changes`. Tells the lesson rooms of the tests that got minutes once committed. |
| `Context`, `Outcome`, `checked_name()` | `outcome.rs` | What a change runs with and returns; the check of a student's id against `expect_name`. |
| `new_batch()`, `record()`, `actions()`, `mark_undone()` | `journal.rs` | `mcp_batches` and `mcp_actions`; the flags' writes (`mcp::flags`) are journalled here too, a batch of one change each. |
| `set()`, `clear()`, `undo()` | `marks.rs` | `set_mark` and `clear_mark` through `results::change::change_in`. |
| `approve()`, `undo()` | `feedback.rs` | `approve_feedback` through `results::feedback::approve_in`. |
| `give()` | `time.rs` | `give_time` through `attempts::teacher::grant_in`, at most 60 minutes; never undone. |
| `Roster`, `of_test()`, `of_group()`, `undo()` | `members.rs` | The students of a test or a group; a student who joined a test stays. |
| `add()`, `undo()` | `accounts.rs` | `add_student`; the undo deletes the account while nobody claimed it. |
| `similar()`, `edits()` | `similar.rs` | Names that may be one student; tested in `similar_tests.rs`. |
| `run()`, `UndoParams`, `UndoAnswer` | `undo.rs` | One change or a batch put back, the last first, all or none; a flag's write goes to `mcp::flags::undo`. |
