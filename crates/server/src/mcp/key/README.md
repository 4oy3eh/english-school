# mcp/key

Claude Code's check of a test's key (`docs/MCP.md`, group B, step 5):
`key_mismatches` (level 0) reads the gap answers the key marked wrong;
`propose_key_answer` (level 2) records which should count, as proposals
that wait for the teacher on the test's results (`results::proposals`). A
proposal never changes the key: the teacher approves it there, and only
then "add this answer to the key" publishes the key and re-marks.

| Item | Where | What it does |
|---|---|---|
| `MismatchParams`, `MismatchAnswer`, `GapMismatch`, `WrongAnswer`, `ProposalState`, `ProposeParams`, `ProposalInput`, `ProposeAnswer`, `Proposed`, `MAX_PROPOSALS`, `MAX_ANSWER` | `mod.rs` | The inputs and answers of the two tools; at most 50 proposals a check and 200 characters an answer. |
| `key_mismatches` (`mismatches::run`) | `mismatches.rs` | The marked works of the test (or of one student), their wrong gap answers (`results::proposals::wrong_gaps`: the key gave less than every mark, no teacher's mark, not blank) grouped by the gap's line across versions and by the answer as `grading::normalize` gives it, the most given first, fenced, each with its last proposal; the students not marked yet; the last check. |
| `propose_key_answer` (`propose::run`) | `propose.rs` | One key check: each proposal checked (a gap the test's students sat, an answer one of them gave that the key marked wrong, not waiting, approved or rejected already, not twice in the call), the check and its proposals stored and journalled as one change, in one transaction. An empty list is a check with nothing to propose. |
| `undo` | `propose.rs` | For `undo_action`: the check marked undone and its waiting proposals withdrawn; refused once the teacher decided one. Nothing is deleted. |
| `KeyState` | `state.rs` | For `pipeline_status`: a work's key gaps are checked when a check of the test (not undone) came after the stop its marks are of, or when it has no wrong gap answer; how many proposals on its answers wait. |

Tests: `crates/server/tests/mcp_key.rs`.
