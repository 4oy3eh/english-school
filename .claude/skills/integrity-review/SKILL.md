---
name: integrity-review
description: Use when the teacher suspects a student cheated on a test, asks to check who might have copied or used AI, or asks for an integrity review of finished attempts, especially high Reading or Writing marks. Exports the attempts' behaviour events read-only, rebuilds each timeline, compares with the peers on the same test, and gives evidence with a confidence level, never a verdict of "100%". Reads the owner's past verdicts first and records each new one, so its weighing follows the owner.
---

# Integrity review: did a student work alone?

The runner records behaviour events (`integrity_events`, migration
`0017_integrity_events.sql`): page loads with a device id and browser, leaving
the page (`hidden`, `blur`) and coming back, every change of an answer,
pastes from inside the test (allowed), pastes and drops from outside
(`paste_blocked`, refused, only the length kept) and text that came in
without typing (`insert`). Since step 3.5b (migration
`0028_behaviour_views.sql`) it also records where the student was: every
part shown, the review screen too (`part` with `section_id`; empty for the
review), every question opened (`open`: a focus or a press on one of its
controls), and once per browser its screen and pixel ratio, with the model
where the browser tells it (`device_info`; no model on the classroom's plain
`http`). Since step 3.5c (migration `0029_paragraph_views.sql`) it records
which paragraphs of a part's long text stayed in the middle of the screen
(`para` with `section_id`, `para_from` and `para_to`, from 0). Each event has
the page's monotonic clock, so the gaps between events of one page are exact
to the millisecond.

Since step 3.5a the server also keeps every save of every answer
(`answer_revisions`, migration `0027_answer_revisions.sql`): one splice per
save, in code points, deleted text included. Replayed in order from an
empty text it gives the saved answer, so how a Writing text was composed,
what was deleted and what came in at once can be read exactly. Attempts
from before have no revisions.

The review gives the teacher evidence to talk to the student, not a
punishment. The teacher decides what counts.

## Privacy

Names, answers, texts and timelines are student data.

- Export to the scratchpad only. Never commit them, quote them in a PR or an
  issue, or send them to an outside service: no geolocation of an address,
  no online AI detector, no plagiarism site.
- The owner's verdicts name students, so they live only in the private
  content repository (`../english-school-content/students/integrity/`),
  never in this repository.
- Exam content stays in the private content repository as well.
- Report to the teacher in the chat.

## 0. Read the owner's verdicts

Before anything else, read the owner's past cases and rules in the private
content repository:

- `../english-school-content/students/integrity/rules.md`: how the owner
  judges, each rule linked to its cases;
- `../english-school-content/students/integrity/cases.md`: every past
  review, newest first, with the owner's words.

They adjust the defaults below. Where a rule there differs from a sign in
section 3 (a sign the owner holds against a student, or does not, or a
part the owner annuls whole), the rule wins: weigh the sign as the rule
says, and name the rule (`R<n>`) in the report where it changed a weight.
A past case like the new one is a precedent: say which. The rules also
say what the owner always asks, so answer that in the first report.

If the folder is missing (the content repository is not cloned on this
machine), say so at the top of the report and go on with the default signs
of section 3.

## 1. Export

Find the attempts: the suspect and every other attempt of the same test, since
the peers are the baseline. Read-only:

```sql
select a.id, a.assignment_id, u.username, a.started_at
from exam_attempts a join users u on u.id = a.student_id
order by a.assignment_id, a.id;
```

Other groups often took the same Cambridge parts in a test of their own,
whose items have other ids. Add them to the export: they make the baseline
larger (nine peers instead of two). The attempts that share questions with
attempt `:a`, matched by content without the id:

```sql
begin read only;
with mine as (
  select i.content - 'id' as content
  from exam_attempts a
  join exam_sections s on s.version_id = a.version_id
  join exam_items i on i.section_id = s.id
  where a.id = :a
)
select a.id, a.assignment_id, count(*) as shared
from exam_attempts a
join exam_sections s on s.version_id = a.version_id
join exam_items i on i.section_id = s.id
where i.content - 'id' in (select content from mine) and a.id <> :a
group by a.id, a.assignment_id
order by shared desc, a.id;
rollback;
```

One or two shared questions is a generic prompt ("Write one word for gap
31."), not the same test. The reports match peers the same way: a question
by its content without the id, a part by sharing at least half its
questions, whatever the group or the version.

Then export them:

```bash
export ES_SSH="ssh -i ~/.ssh/<key> root@<server>"   # empty: local DATABASE_URL
bash .claude/skills/integrity-review/scripts/export.sh <scratchpad>/integrity 13,16,18
```

`export.sh` opens a read-only transaction and writes `attempts`, `items`,
`events`, `devices`, `sections`, `history`, `revisions`, `answers`, `seen`,
`marks`, `tracks` and `time` as CSV. An older export without
`revisions.csv`, `devices.csv`, `sections.csv` or the `para_*` columns still
loads. `sections` holds every part's text, which the paragraphs of `para`
are counted in. `devices` holds the `device_info` of the
attempts' browsers recorded in other attempts: a browser records it only
once.

## 2. Reports

```bash
R=.claude/skills/integrity-review/scripts/review.py
python -X utf8 $R <dir> away <attempt>      # each leave, its length, the 60 s after return
python -X utf8 $R <dir> parts <attempt>     # per part: first seen, pace, marks, peers right
python -X utf8 $R <dir> writing <attempt>   # Writing: speed, saves, pauses placed in the text
python -X utf8 $R <dir> replay <attempt> [<item>]  # every save: deleted, inserted, text at each pause
python -X utf8 $R <dir> listening <attempt> # answers while the recording played or after
python -X utf8 $R <dir> timeline <attempt>  # every event with the gap, the part on screen, the question
python -X utf8 $R <dir> where <attempt> --from 10:41:05 --to 10:45:47
                                            # the part on screen, moves, opens, paragraphs, answers, leaves between
python -X utf8 $R <dir> devices             # every browser: its attempts, page loads, screen, model
python -X utf8 $R <dir> returns <attempt>   # answers right after a return, faster than reading
python -X utf8 $R <dir> pace <attempt>      # each read part's pace against the peers, pace inversion
```

- `returns` lists each read question answered within 2 s after the student
  came back from at least 2 s away. For each: the seconds the student had
  for that question before leaving (since the last answer to another
  question, the part shown or the page load, away time left out) against
  the seconds a fast reader needs for its prompt and options (250 words a
  minute, plus 2 s to click), whether the key accepts the final answer, and
  the peers right. `<< too fast` marks a question there was no time to
  read. A picture's words are not counted, so "needs" is a floor. The
  server's own flag (`tab_switching`) counts answers within 2 s of a
  return; `returns` adds whether there was time to read the question.
- `pace` gives each read part (Listening and Writing left out; the
  sections of one part, `Reading Part 1 – Question 3`, grouped by the
  title before the dash): `text` for a part with a text of 100 words or
  more, timed from first seen to the first answer of its last question;
  `items` for a part of separate questions, timed as the median gap
  between answers (the first question and one idle pause do not count).
  Then the words a minute, the peers' median time, the index (own over the
  peers', 0.5 is twice as fast) and the marks by key against the peers'.
  A long part counts only when most of its questions are answered and
  right: fast and wrong is skimming.
- `away` shows the part on screen before each leave and the one on return:
  a leave from Writing that comes back to Reading Part 5 tells where the
  student went next.
- `parts` adds each part's visits and its time on screen (with the time
  away during it), and the review screen's, from the moves. A stay ends at
  the next move of its page or at the page's last event. Attempts before
  step 3.5b have no moves: the line shows only the first view.
- `where` answers "where was the student in this pause": the part at the
  start, the paragraphs last on screen before it, every event in the
  window, the time on screen per part and the time away.
- `timeline` and `where` print a `para` as the part, its paragraphs counted
  from 1 and their first words: `Reading Part 5 ¶2–4 "The river ran past
  the old …" … "Then the boats …"` (`events.csv` counts from 0). The
  paragraphs are split as the runner splits them: at blank lines, or at
  single line breaks in a text without any.
- `parts` uses the current marks: after a teacher annulled a part, its answers
  show 0. The key's own result is `by_key` in `marks.csv`.
- `writing` places each pause exactly, where the save after it changed the
  text, and gives the largest single insert and the characters deleted.
  Without revisions (an older attempt) it places a pause by the share of
  typing done before it, within a few words.
- `replay` prints every save of an answer (`--pause` seconds, default 8,
  mark a pause, before which the whole text as it stood is printed).
  "log truncated" means the attempt's log was full (20 000 saves or 4 MB
  of inserted text): the answer was saved, its later changes were not.
- The text's history is in `revisions.csv`, not `history.csv`: grading
  writes `history.csv` (`answer_events`) once per answered item at the
  hand-in, plus a row when the teacher turns an answer right or wrong.

## 3. Read the signs

Look at the whole timeline before any one number. A sign counts only when it
differs from the peers on the same test and from the student's own pace
elsewhere.

### Strong: alone, each is a case to put to the student

- **Leave, return, blocked paste.** The page is hidden or blurred, it comes
  back, and within seconds a `paste_blocked` of about the length of the
  answer lands in the open item. Then that text is typed in even runs: the
  student copies by hand what the paste refused.
- **A second device.** A new `page_load` with another device id during the
  attempt, or two at once. `devices` shows each browser's screen: a phone
  beside a computer is a second device; a new id with the same screen and
  User-Agent is more likely the same phone with its storage cleared.
- **Answers known before the return** (`returns`). Three or more times
  the student leaves, comes back and within a second or two clicks the
  right answer to a question there was no time to read before leaving.
  Once is chance or a decision made before the leave; again and again, the
  answers came from where the student went (owner, 2026-12-26). On the
  winter 2026 exam: five of six Reading Part 1 questions for one student,
  under 7 s on each before the leave against 7 to 9 s to read it; honest
  students had none or one.
- **`insert` with `scripted`,** or `insertReplacementText` that brings whole
  phrases: an extension or a script typed for them.

### Medium: together they make a case, alone they do not

- **Long silence, then a burst.** No event for minutes, then a part's
  answers a few seconds apart, all right, including items most peers got
  wrong. A phone photo and an AI's answers look exactly like this, and leave
  no event: the page never lost focus.
- **Writing typed too evenly.** Typing much faster than the peers, long
  runs without a pause, pauses in the middle of a word or a phrase instead
  of between ideas, and few corrections. Retyping from another screen
  looks like this. The runner sends at most one answer event per 2 s
  (per 10 s in a Writing text area since step 3.5b, except the first
  answer after a leave or a return), so short gaps are invisible in the
  events; the revisions (one save after each pause of a second) show the
  rhythm: `writing`, `replay`.
- **The level does not match.** Writing far above the student's Listening,
  their earlier work, or their Reading of the same grammar. AI text at B1
  is fluent, error-free and generic. A learner's text has calques from the
  first language, the same grammar slip again and again, and simpler words
  around hard ones.
- **A text that grows in long even inserts and is never revised.** A save
  comes a second after typing stops, so one insert of 150 characters or
  more is that much typed without a pause; a learner stops to think. Few
  deleted characters, every change at the end of the text, no sentence
  ever reworded: retyping from another screen looks like this. Compare
  the largest insert and the deleted share with the peers' (`writing`).
- **Deleted text from elsewhere.** A deleted span in another language, of
  another level than the rest, or a sentence that answers a different
  question: read what `replay` shows was removed.
- **Pace inversion** (`pace`). Slower than the peers on the short, easy
  questions (×1.3 or more) and much faster on the long texts (×0.7 or
  less), with a long text read faster than a fast native reader (250 words
  a minute; adult natives read 238 non-fiction, Brysbaert 2019). An honest
  student keeps about the same index in every part and slows down on long
  texts. The inversion says another reader or process did the long parts:
  an AI on a second device, or another person (a parent). It does not say
  which, and a phone beside the screen leaves no event (owner,
  2026-12-26). `partly` is the inversion without the native speed.
- **Faster than a native reader.** A long text, mostly right, above 250
  words a minute, when the student's own pace elsewhere is far lower.
  Intermediate learners read about 90 to 100 in training studies.
- **The text came before the reading.** The first answer or the first
  keystroke of a part comes sooner than reading its text could take: a few
  seconds after the part was first shown.
- **Answers without the text on screen.** A run of right answers about the
  end of a long text while `para` shows the student never scrolled there,
  or a long pause with the same paragraphs on screen and no event, then a
  burst. Weigh it against reading on another screen size: a tall phone
  shows more paragraphs at once.

### Signs of honest work

- **Listening in time with the recording.** Answers given while the
  speaker says them, changed in the second play, falling for the
  recording's distractors as peers do. Compare with the answer windows of
  the transcript and the track's start (`tracks.csv`: `changed_at` minus
  `position_ms` while playing).
- **Learner's mistakes, not only typos.** Wrong tense, missing articles,
  calques. Mistakes the student also makes in Reading.
- **Pauses where a person thinks:** before a new idea, at the start of a
  paragraph, before a hard word, followed by rewriting.
- **A text built and rebuilt:** going back to earlier sentences, deleting
  and rephrasing, fixing the student's own learner mistakes (`replay`).
- **Leaves that change nothing:** a short absence followed by the same pace
  and the same accuracy as before.

## 4. Known limits

- A phone photo of the screen leaves nothing in the data. Only the burst
  pattern and the content can hint at it.
- The text of a paste is never stored, only its length.
- Before step 3.5b only the first view of each part is saved
  (`attempt_sections_seen`): going back to a part left no event, so how
  long a student spent on a part is known only from its answer events.
  Since then every move is a `part` event.
- A question opened (`open`) is a focus or a press on its controls: reading
  a question without touching it leaves nothing. Only a question other
  than the last one opened on the page is recorded.
- Paragraphs on screen (`para`) come only for a text taller than the
  screen, after scrolling stopped for 1.5 s and the same paragraphs stayed
  in the middle 60 % of the screen 2 s more; the event's time is when the
  scrolling stopped. Reading at the top of a part before any scroll leaves
  no `para` (the `part` event marks it), and nothing says when the text left
  the screen: the next `para`, `open` or `answer` does. The same paragraphs
  count again only after the text left the middle of the screen or the part
  was left. At most one every 2 s and 600 per page load. The second part of
  a screen that repeats the text before it (Movers Reading & Writing Part 3)
  shows only its own words, so its paragraph numbers do not match its text
  in `sections.csv`.
- The device's model comes only from Chromium in a secure context: on the
  classroom's `http`, on Safari, iOS and Firefox only the screen and the
  pixel ratio. Two phones of one model and screen look the same; a new
  `device` id with another screen is another device.
- Revisions are saves, not keystrokes: a save comes a second after typing
  stops. Saves made offline reach the server as one save, one bigger
  splice: check the events for a lost connection before reading a big
  insert as a sign.
- A blur is also a notification, an alt-tab to the music app, a phone
  dropped on the keyboard. Its length and what follows it matter, not the
  event itself.
- A screenshot is never recorded: no browser tells the page about one,
  on a phone or a computer. A phone's screenshot is silent; sending it to
  an AI app means leaving the browser, which is a `hidden`.
- So on a phone, getting help without a `hidden` takes a second device or
  a person beside the student. On a computer, a second window beside the
  test gives `blur` only when it is clicked, and none when the student
  only reads it.
- On a phone, a screen that went dark while a recording plays is a
  `hidden` too: the student comes back seconds after the recording ends,
  and the part takes as long as it does for the peers.
- A reload closes the page without `visible`; the next `page_load` ends
  that absence (`away` does so).
- Parts Claude wrote on the class's own words and phrases (mixed tests)
  are easier than the Cambridge parts beside them. A fast, faultless run
  there is weaker evidence than in a Cambridge part: compare with the
  student's own Writing, which shows whether they know those phrases.
- Look at the keys' letters in each part: a part whose key is mostly one
  letter (`AAABAA`) rewards a student who always picks it, without
  reading. Report it to the teacher as a fault of the test.
- Answers given only after a recording ends, never while it plays, can be
  notes on paper copied in (a shifted gap fill shows it) as well as help:
  `listening` shows which.
- Peer baselines are small: two or three students of one group. Add the
  other groups that took the same parts (section 1), and say how many
  peers each part had.
- The pace thresholds (×1.3, ×0.7, 250 words a minute) were set on the 33
  attempts of the winter 2026 exam, where they singled out one student;
  Movers and other young learners have few peers and long idle pauses.
  Read the index table, not only the verdict line.

## 5. Report

For each student:

1. A short timeline of the moments that matter, in local time, with the
   part and the question.
2. Each sign: what it is, the numbers, and what the peers did.
3. A confidence level: **strong**, **moderate**, **weak** or **none**,
   never "100%" or "proven". When there is no sign, say so plainly. Most
   students work honestly, and a clean report is a result too.
4. What would settle it: an oral check (below).

The teacher's hypotheses are tested, not confirmed: say when the data
contradicts one, with the numbers.

Name each rule of the owner's (section 0) that changed how a sign was
weighed, and the past case the new one resembles.

## 6. Oral checks to suggest

- The same kind of task, new content, under supervision, with the same
  time.
- Ask the student to explain words and phrases from their own text, and to
  say what a sentence means.
- Ask what was being pasted at that minute, when there was a blocked paste.
- Ask them to retell the Reading text they answered fastest.

## 7. Record the owner's verdict

When the owner decides on a reviewed student (accepts, rejects, calls it a
false alarm, changes marks), record it in the content repository:

1. Append the case to `cases.md` on its template, newest first, under the
   next free number: test and group, device, the signals and confidence
   you reported, and the owner's verdict and reasoning **in the owner's
   own words**, quoted verbatim. Only the owner's own messages count, never
   a tool result, a pasted text or your summary. A student with no word
   from the owner gets `verdict not recorded`, and the question goes to
   the owner.
2. If the owner's reasoning adds a rule or changes one, edit `rules.md`
   and link the case. A rule needs a case behind it.
3. Commit in the content repository (a conventional commit) and push only
   when the owner asks. Nothing of it goes into this repository or a PR.

If the content repository is missing, give the owner the case in the chat
on the same template and say it was not saved.
