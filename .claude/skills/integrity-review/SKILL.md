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
without typing (`insert`). Each event has the page's monotonic clock, so the
gaps between events of one page are exact to the millisecond.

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

Then export them:

```bash
export ES_SSH="ssh -i ~/.ssh/<key> root@<server>"   # empty: local DATABASE_URL
bash .claude/skills/integrity-review/scripts/export.sh <scratchpad>/integrity 13,16,18
```

`export.sh` opens a read-only transaction and writes `attempts`, `items`,
`events`, `history`, `answers`, `seen`, `marks`, `tracks` and `time` as CSV.

## 2. Reports

```bash
R=.claude/skills/integrity-review/scripts/review.py
python -X utf8 $R <dir> away <attempt>      # each leave, its length, the 60 s after return
python -X utf8 $R <dir> parts <attempt>     # per part: first seen, pace, marks, peers right
python -X utf8 $R <dir> writing <attempt>   # Writing: speed, saves, pauses placed in the text
python -X utf8 $R <dir> listening <attempt> # answers while the recording played or after
python -X utf8 $R <dir> timeline <attempt>  # every event with the gap before it
```

- `parts` uses the current marks: after a teacher annulled a part, its answers
  show 0. The key's own result is `by_key` in `marks.csv`.
- `writing` places a pause by the share of typing done before it. The place
  is approximate, within a few words.
- The text's own history is in `history.csv`: the saved versions of the
  answer, one per save.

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
  attempt, or two at once.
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
  looks like this. The runner sends at most one answer event per 2 s, so
  short gaps are invisible; the answer's saves (one after each pause of a
  second) show a letter-by-letter typist.
- **The level does not match.** Writing far above the student's Listening,
  their earlier work, or their Reading of the same grammar. AI text at B1
  is fluent, error-free and generic. A learner's text has calques from the
  first language, the same grammar slip again and again, and simpler words
  around hard ones.
- **The text came before the reading.** The first answer or the first
  keystroke of a part comes sooner than reading its text could take: a few
  seconds after the part was first shown.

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
- **Leaves that change nothing:** a short absence followed by the same pace
  and the same accuracy as before.

## 4. Known limits

- A phone photo of the screen leaves nothing in the data. Only the burst
  pattern and the content can hint at it.
- The text of a paste is never stored, only its length.
- Only the first view of each part is saved (`attempt_sections_seen`).
  Going back to a part leaves no event, so how long a student spent on a
  part is known only from its answer events.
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
- Peer baselines are small: two or three students. Say so.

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
