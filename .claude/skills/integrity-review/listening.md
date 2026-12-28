# Listening answers against their clues

`review.py listening` prints each part's recording with its answers in
seconds from its start, then, with the content repository cloned beside
this one, every answer against its **clues**: the moments its answer is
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
  was known before it was heard), `in time` (from a clue's start to 10 s
  after its end; the seconds shown count from the start) or `far`
  (decided later, with no clue of its own near; `after the recording
  ended` when it was), right or wrong. A `far` answer in time with another
  question's clue names it (`in time with L14's clue`). When the answer
  changed, where the first one fell and every answer's moment.
- `L12` is the question's number in the Listening paper; `(high)`,
  `(medium)`, `(low)` the clue file's confidence in the clue's place.
- Per part and for the whole paper: the counts, how many of the `before`
  and `far` answers are right, and the chance of that many right choices
  by guessing alone (a written answer cannot be guessed).
- The recording's start comes from `tracks.csv`: `changed_at` minus
  `position_ms` while it plays or stopped, the end minus the file's length
  once it ended. A stop and a resume after a reload shift the earlier
  answers by the pause: check `away` and the page loads before trusting a
  `before` near the start.

## The sign

Answers given before the first hearing's clue were known before they were
heard: one can be a lucky guess on a three-option question; several right
ones are a strong sign, alone a case to put to the student. Many right
answers `far` from every clue, at random moments long after the answer
was heard and out of order, with none `in time`, are the copied pattern;
the chance by guessing beside them says how much luck it would take. One
far answer is a guess or a second thought, and a run of answers right
after a part or the recording ends, in question order, is a student who
waits for the end or copies notes from paper (`limits.md`).

Honest work looks like answers `in time` with their clues, some changed on
the second hearing, falling for the recording's distractors as peers do.
