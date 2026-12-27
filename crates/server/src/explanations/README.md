# explanations

Explanations of items, first experiment (step 4.3). The teacher asks for
drafts on random published items. An `item.explain` job of the AI layer
(`../ai/`) writes why the key is right, in English, Ukrainian and
Russian. The teacher marks each draft satisfied or not, corrects it, and
only an approved text is shown (domain rule 1). The marks are kept: they
measure how often a draft is right, how long it should be and what is
worth explaining. No student gets an explanation yet; later only in
homework, never during an exam. The decisions and the research behind
them are in `docs/DECISIONS.md`, "Explanations".

| Item | Where | What it does |
|---|---|---|
| `routes` | `mod.rs` | The teacher's routes (below). |
| `KIND`, `Length`, `shown_language` | `prompt.rs` | `item.explain`; the length a draft is asked for (`short`: 40 words, `full`: 100), drawn at random per draft, with a hard limit of half again; the language a text is shown and judged in: English from B2 up, else the school's (`school_settings.feedback_language`, Settings › AI). |
| `Basis`, `basis`, `item_type` | `prompt.rs` | What the AI is shown of an item: level, type, the text it refers to (a pool with its options), the question and the key (a choice's options and key by their words, without letters, as in `results::feedback_prompt`). `None` for what it cannot explain: the reasoning test, a listening section (no transcripts yet), a picture anywhere in the item or its section, writing, colouring, the reasoning types. |
| `prompt`, `Texts`, `check` | `prompt.rs` | The job's prompt (the item fenced with a random id, as in `results::feedback_prompt`; an option named by its words, never by a letter or its place), the three texts of a result, and the check: each 1 to 2000 characters and within the length's hard limit. A result that does not fit is refused, so the provider fails and the next one gets the job. |
| `check_result` | `drafts.rs` | `ai::kinds::accept` for `item.explain`: reads the job's length and checks the result. |
| drafts, review | `drafts.rs` | Queues drafts on random candidates (published, explainable, no draft that did not fail), holding the `school_settings` row so two teachers asking at once do not draft one item twice; the queue the teacher reviews (unmarked drafts oldest first; a failed draft leaves it once its item is drafted again); the mark (`review_of`: satisfied stands alone, unsatisfied needs a reason and a comment, corrected texts optional). A draft marked before is marked again. |
| `Reason`, `Reviewed`, `Stats`, `stats`, `median` | `stats.rs` | The reasons of an unsatisfied mark (`wrong`, `too_long`, `too_short`, `unclear`, `not_needed`) and what the marks show: the satisfied share, per length (with the median words of the drafts and of the approved texts in the language they were judged in), per item type, and per reason. Pure. |
| `Target`, `target`, `Existing`, `existing`, `Written`, `store`, `Withdrawal`, `withdraw` | `proposed.rs` | Drafts Claude Code writes through MCP (`propose_explanation`, `../mcp/explain.rs`): the question as a draft would explain it (its line, place, basis, whether its version was published, the language it is judged in), with the school's settings row held as the random drafts hold it; what its line has already (a waiting draft, a current approved text, the teacher's "not worth explaining"); the draft stored as an `item.explain` job already done by `claude_code` with the model id in an `ai_calls` row (no tokens, latency 0: the app made no call); and its withdrawal while no teacher marked it (the row locked first, as the mark locks it). |
| `ItemExplanation` | `approved.rs` | An item's approved text for the preview: the text last approved for its line (`COALESCE(lineage, id)`, so a draft's copy keeps it), in the language it is shown in, `stale` once the question differs from what the AI saw. |

Tables (migration `0021_explanations.sql`): `explanation_jobs` (the item
a job explains, its line, its basis, the length and language, who asked;
`withdrawn_at`, migration 0032, for a draft Claude Code took back: never
listed, never marked, kept)
and `explanation_reviews` (the mark, the reason and comment, the approved
texts). The AI's own text stays in `ai_jobs.result`.

Routes, for a teacher (`401` without a session, `403` for a student):

| Route | Answer |
|---|---|
| `GET /api/explanations` | `{"drafts", "stats"}`: the drafts waiting for a mark, each with the AI's state, texts and word count, its exam, and its section with only that item (as the student sees it); and the statistics |
| `POST /api/explanations/drafts` | `{"count"}`, 1 to 50: queues drafts on that many random items and answers like `GET`; `422` for another count or when no item is left to explain |
| `PUT /api/explanations/{job_id}/review` | `{"satisfied", "reason"?, "comment"?, "texts"?}`: the draft with its mark; `404` for an unknown draft, `422` before the AI wrote it or for a mark that does not fit |
| `GET /api/exams/{id}/explanations` | The approved explanations of the items of the exam's current version, in exam order; `404` for an unknown exam |

Tests: `prompt_tests.rs` and `stats_tests.rs` beside the code;
`tests/mcp_explanations.rs` for Claude Code's drafts;
`tests/explanations.rs` with a fake provider (a batch drafted, a refused
result, marked and counted; marks that do not fit; no route for a
student; a stale text after an edit and the school's language).
