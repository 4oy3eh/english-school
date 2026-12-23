# grading

Marking answers by the answer key (step 3.3a), ported from the old
version's `app/grading/` and checked against the Cambridge handbooks. Pure
functions: no clock, no database, nothing from the integrity data. The
grading of attempts (`../results/`, step 3.3b) and the lesson room both
use `grade`, so a lesson and an exam mark an answer the same way.

Spelling must be right everywhere, Listening included (owner,
2026-12-21): an answer is right when it is in the key, and an answer not
in it is wrong (owner, 2026-12-22): what else should count is added to the
key when the exam is made, so no answer waits for a teacher. What never
decides an answer: case, spaces, typographic quotes and apostrophes,
punctuation around it, `ё` for `е`, and a number written in words or
digits. The key's `accepted_variants` are the misspellings Cambridge's own
key accepts.

| Item | Where | What it does |
|---|---|---|
| `grade`, `Mark`, `Note` | `mod.rs` | The marks of one answer to one item at the exam's level, with why (`Note`); `None` for what a person marks (writing, colouring, drawing). |
| `GapKey`, `gap::grade` | `gap.rs` | A typed gap: word limit (two answers or too many words score 0, unless the answer is in the key), the key, `rejected` forms and values, numbers by value, `partial` answers; an old exam's `review_unmatched` is not read. Tests: `gap_tests.rs`. |
| `KwtKey`, `kwt::grade` | `kwt.rs` | Key word transformation: word limits with contractions counted in full, the key word unchanged, a mark per right half over every accepted answer and split point. Tests: `kwt_tests.rs`. |
| `choose_one`, `Task`, `Role` | `choose_one.rs` | B1 Writing "choose one": which task of a group counts (the written one the teacher picked, else the best marked), so one task is always in the maximum. |
| `canonical_numbers`, `ordinal_suffix` | `numbers.rs` | Numbers written in words (0 to 999, cardinal or ordinal) as digits. Tests: `numbers_tests.rs`. |
| `answer_words`, `tokens`, `comparable` | `words.rs` | Cambridge word counting (`can't` is one word at B2 only) and contractions in full (`didn't` is `did not`). |
| `normalize`, `fold_typography` | `normalize.rs` | Case, spaces and typographic characters folded. |
| `WritingScale`, `Criterion`, `scale_of` | `writing_scale.rs` | Cambridge's assessment scales of writing word for word, with the handbook page of each (step 4.2a): the subscales of a writing task at its level, their top marks and what each band means; `None` for Pre A1 Starters and the reasoning test. |
| `WritingTask`, `prompt`, `fence`, `check`, `Assessment` | `writing.rs` | The prompt of a `writing.grade` job (the scale, the task, the word count in code, the student's text fenced with a random id) and the check of its result: every subscale once in its order, a whole mark within its range, a reason and the feedback of bounded length. Tests: `writing_tests.rs`. |
