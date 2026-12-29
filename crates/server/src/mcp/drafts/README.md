# mcp/drafts

Claude Code's level 2 writes (`docs/MCP.md`, groups D and E, steps 8 and
9): exam **drafts only**. An exam imported from the content folder or
composed of bank sections is a draft; an
edit goes to the exam's draft, made from its current version when it has
none, as the editor does. A published version never changes, and nothing
reaches a student before a teacher publishes the draft in the app (domain
rule 1). Each call is journalled in `mcp_actions` (kinds `import_exam_draft`,
`edit_exam_draft`, migration 0033; `compose_exam_draft`, 0034) and is never undone: `undo_action` keeps
it and says so.

`import_listening_clues` (step 12, kind `import_listening_clues`, migration
0040) stores an exam's Listening clue times, which only the integrity
review reads; journalled and never undone the same way: calling it again
replaces them.

| Item | Where | What it does |
|---|---|---|
| `CluesParams`, `CluesAnswer` | `mod.rs` | The input and answer of `import_listening_clues`. |
| `import_listening_clues` (`clues::run`) | `clues.rs` | The clue file `assets-src/listening-clues.json` of a content folder's exam already in the bank (found by the exam file's id), stored for every version's Listening items with `exams::clues::store_clues` in the same transaction as its journal entry, replacing the clues they had. A refused file stores nothing. |
| `ImportParams`, `ImportAnswer`, `EditParams`, `Operation`, `EditAnswer`, `Created`, `MAX_OPERATIONS` | `mod.rs` | The inputs and answers; at most 100 operations a call. `journalled` writes one call as a batch of one change. |
| `import_exam_draft` (`import::run`) | `import.rs` | A folder of the content folder by the name its listing gives (`exams::find_exam`, so no path leaves the folder), imported with `exams::stage_exam` (with its clue file, when the folder has one) in the same transaction as its journal entry; the copied files are removed when the journal fails. A wrong name lists the folders not in the bank yet; an exam in the bank already names its id. |
| `edit_exam_draft` (`edit::run`) | `edit.rs` | `exams::locked_draft` (the draft, made from the current version when there is none, locked), then each operation through `exams::draft` in order, all or none: `set_item` (the fields given set over the stored item, checked to be an `Item`), `add_item`, `remove_item`, `order_items`, `set_section`, `add_section`, `remove_section`, `order_sections`. No operations: the outline only, journalled only when the call made the draft. `show` gives items whole. |
| `compose_exam_draft` (`compose::run`), `ComposeParams`, `ComposeAnswer` | `compose.rs` | A new exam of copies of sections of published exams of one level (`exams::compose::stage_composed`), journalled in the same transaction; the copied files are removed when the journal or the commit fails. Answers with the outline. |
| `outline`, `DraftView`, `ProblemView` | `outline.rs` | The current version compact: sections (id, title, skill, stimulus kind, fixed order) and items (id, type, question and key as words), the problems that stop publishing, the preview link. |

Tests: `crates/server/tests/mcp_drafts.rs`, `crates/server/tests/mcp_exams.rs`.
