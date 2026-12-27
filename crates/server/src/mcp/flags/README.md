# mcp/flags

Claude Code's integrity review written into the app (`docs/MCP.md`, group G,
step 4a): `flag_student` and `withdraw_flag`, at the "flags" level, allowed
without asking and journalled. A flag never changes a mark or stops an
attempt; only teachers see it (`integrity::reviews` reads it for the results
table, the work's behaviour and the MCP status tools).

| Item | Where | What it does |
|---|---|---|
| `FlagParams`, `SignInput`, `FlagAnswer`, `RaisedFlag`, `WithdrawParams`, `WithdrawAnswer`, `MAX_SIGNS`, `MAX_EVIDENCE` | `mod.rs` | The inputs and answers of the two tools; at most 20 signs a review and 2000 characters of evidence a sign. |
| `flag_student` (`raise::run`) | `raise.rs` | One review of a part (a section id, `part_id` in `student_work`) or of the whole attempt: the student checked against `expect_name`, each part checked to be the test's, the attempt's time read (`during_test`), the review and its flags stored, and one journal entry with the flags it replaced, all in one transaction. No sign: the part was reviewed clean. |
| `withdraw_flag` (`withdraw::run`) | `withdraw.rs` | A current flag withdrawn with the reason and the model id; refused when withdrawn already or replaced by a later review. |
| `undo` | `withdraw.rs` | For `undo_action`: an undone review is marked `undone_at`, so the flags it replaced are current again; an undone withdrawal brings the flag back. Nothing is deleted. |

Tests: `crates/server/tests/mcp_flags.rs`.
