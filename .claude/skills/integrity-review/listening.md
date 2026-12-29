# Listening answers against their clues

The MCP tool `behaviour_timeline` (report `listening`) gives the same
numbers from the clue times stored in the app (`docs/MCP.md`, step 12),
and `integrity_flags` its signs `before_clue`, `far_right`,
`never_played` and `changed_after`. `review.py listening` prints each
part's recording with its answers in seconds from its start, then, with
the content repository cloned beside this one, every answer against its
**clues**: the moments its answer is
heard on each hearing (`h1`, `h2`, in the recording's own time).

## Where the clues come from

`../english-school-content/exams/*/assets-src/listening-clues.json`, made
when an exam is built by `tools/listening_clues.py` in the content
repository, from local word-level transcripts of the recordings: a gap by
its key, any other question by the words that give its answer (its
anchor). `--clues` names another clue file or folder. The export's items
are matched to the clue file's questions by content (prompt, picture,
options), never by id, so another group's copy of the same Listening finds
them too. Items without a match are listed (`no clue for`).

## What it prints

- Per answer: `before` (earlier than the first hearing's clue: the answer
  was known before it was heard), `in time` (from a clue's start to 30 s
  after its end; the seconds shown count from the start) or `far`
  (decided later, with no clue of its own near; with how many seconds
  after the recording ended when it was), right or wrong. A `far` answer
  in time with another question's clue names it (`in time with L14's
  clue`). When the answer changed, where the first one fell and every
  answer's moment.
- The window is 30 s after the clue's end because students answer when the
  speaker finishes the extract, not when the answer is said: on 87 real
  attempts (1952 answers, 2026-12-28) a 10 s window left 32.5 % of the
  answers given during the recording `far`, 61 % of them 10–30 s after
  their clue.
- `L12` is the question's number in the Listening paper; `(high)`,
  `(medium)`, `(low)` the clue file's confidence in the clue's place.
- Per part and for the whole paper, the answers in groups, each with how
  many are right: `before`; `during` the recording (`in time`, and `far`
  while it played); `right after` its end (60 s at most); `late` (61–120 s
  after the end); `far after` (more than 120 s). The chance of the right
  `before` choices by guessing alone, and apart the chance of the right
  `far` ones (a written answer cannot be guessed).
- `batch after the part`: at least three answers entered after the
  recording ended, each at most 10 s after the one before, whether they
  are in question order, how many are right, beside the student's own
  `in time` answers and the peers on the same items. Then `a sign:` with
  its reasons, or `not a sign by itself`.
- Last, the student's line for the summary: `during N, right after N,
  late N, far after N (before N)`.
- The recording's start comes from `tracks.csv`: `changed_at` minus
  `position_ms` while it plays or stopped, the end minus the file's length
  once it ended. A stop and a resume after a reload shift the earlier
  answers by the pause: check `away` and the page loads before trusting a
  `before` near the start.

## The sign

`before` rests on the chance by guessing, not on the count. On the real
attempts about 12 % of all answers fall before the clue and 46 % of those
are right, with three options (a third by guessing): students guess from
what leads up to the clue. A few right `before` answers are ordinary; a
small chance by guessing (well under 1 %), or right answers tens of
seconds before the extract started, is a case to put to the student.

Many right answers `far` from every clue, at random moments long after the
answer was heard and out of order, with none `in time`, are the copied
pattern; the chance by guessing beside them says how much luck it would
take. One far answer is a guess or a second thought.

A batch after the part is not a sign by itself: a student who writes on
paper and copies in, or waits for the end, enters a part in one run, in
question order; answers shifted by one box prove the paper. It becomes a
sign, and the report says so, when:

- it is much more accurate (30 points or more) than the student's own
  `in time` answers, or, with fewer than three of them, than the peers on
  the same items;
- it is out of question order;
- a leave, or no event for two minutes or more, comes right before it;
- answers wrong when the recording ended became right in it (into the
  key's words after the recording).

Answers `right after` the end are still the student's own decision held
in mind; `late` and `far after` are not, without notes (`limits.md`).

Honest work looks like answers `in time` with their clues, some changed on
the second hearing, falling for the recording's distractors as peers do.
