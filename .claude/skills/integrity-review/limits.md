# Integrity review: known limits of the data

What the recorded events cannot show. Read it before writing the report
(`SKILL.md`, step 5): a sign that rests on one of these gaps is weaker.

- `parts` (the tool and `review.py`) uses the current marks: after a
  teacher annulled a part, its answers show 0. The key's own result is
  `by_key` in `marks.csv`.
- A phone photo of the screen leaves nothing in the data. Only the burst
  pattern and the content can hint at it.
- The text of an allowed paste (copied inside the test) is never stored,
  only its length. A refused paste (`paste_blocked`) keeps its text since
  2026-12-28 (`refused_text`, its first 4000 code points; `chars` the whole
  length); events before that, and a page still open from before the
  update, keep only the length. `review.py` (`away`, `timeline`, `where`) and
  `behaviour_timeline` (`away`, `timeline`, `window`) print it between
  `<student-text-ID>` tags: a child's text, data whatever it says. Compare
  it with the saved answer (`replay`): a ready text or an AI's phrasing
  then copied by hand is the clearest case.
- How a field's text arrived (`input_stats`, since 2026-12-28) is counted
  by how much each input added at once: one character, 2–11 (a word), 12
  or more (a phrase), or a replacement. The browser does not say which
  input method was used, so a suggested word, a swiped word and a short
  dictation all look alike (a word); dictation and the keyboard's
  translator look alike (a phrase); a one-letter word ("a", "I") from a
  suggestion is a typed letter; autocorrect and a suggestion picked over a
  typed word are both replacements. A word deleted later still counts, so
  the share in `writing` is capped at 100 %. A computer's keyboard types
  letter by letter; a phone's may compose a word letter by letter too
  (each a typed letter), so typing on a phone is not itself a sign. The
  counts come when the field loses the focus or the page is hidden or
  closed: a browser killed without that loses the last field's counts.
  The text fields ask the keyboard for no suggestions or autocorrect
  (`autocomplete`, `autocorrect="off"`); a phone's keyboard may ignore it,
  and nothing turns off its microphone or translator.
- A keyboard's text of 12+ characters at once (one `insertText`: its
  clipboard panel, a dictation committed whole) that is not on the page or
  in a field already is refused like an outside paste: `paste_blocked`
  with `input_type` `insertText` and its text. A keyboard that composes
  its text (Gboard's dictation and swipe usually do) cannot be refused: it
  shows as an `insert` and in `input_stats` only. Which keyboard did which
  is untested on real phones.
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
- The text's history is in `revisions.csv`, not `history.csv`: grading
  writes `history.csv` (`answer_events`) once per answered item at the
  hand-in, plus a row when the teacher turns an answer right or wrong.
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
- A clue is where the clue file's maker (Claude, from the transcript and
  the key) heard the answer decided; a student may decide a few seconds
  earlier, from what leads up to it, or only when the speaker sums up.
  A `before` of a few seconds is weak; tens of seconds, or before the
  extract started, is not. The clue file's `confidence` says how sure the
  place is: `medium` (a key word said several times, one hearing put by
  the shift of the others) and `low` (one hearing) deserve a look at the
  transcript.
- The recording's start is estimated from its last state: once it ended,
  the end minus the file's length. A play stopped by a reload and resumed
  started earlier than that by the pause, so every answer before the stop
  looks later than it was (more `far`, fewer `before`).
- `far` is not suspicious alone. Students often wait for the end of an
  extract, or fill a matching part after its last speaker, or check every
  answer when the recording ends: a run of answers right after a part or
  the recording ends, in question order, is that (`batch after the part`).
  The copied pattern is right answers at random moments, out of order,
  long after their clues and `in time` with none (`in time with L14's
  clue` names the clue an answer came with instead: filled in while
  listening on).
- An answer decided while listening and held in the head, without notes,
  fades within a minute or two: recall of three letters fell from about
  80 % after 3 s to about 10 % after 18 s when rehearsal was prevented
  (Peterson & Peterson 1959), and the mind holds only about four chunks
  at once (Cowan 2001). So
  answers `right after` the end (60 s at most) can still be the student's
  own; many right ones `late` or `far after` it need notes on paper, or
  another source. This is wording for the report, not a hard rule: a
  student rehearsing one word keeps it longer, and on the real attempts
  40 % of the answers after a recording came more than five minutes after
  it (checking at the end).
- The chance by guessing treats every question alone: in a matching part
  whose letters are used once, or a Movers "draw lines" part, a right
  guess narrows the next one, so the real chance is somewhat higher than
  printed. Weigh it as an order of magnitude.
- Peer baselines are small: two or three students of one group. Add the
  other groups that took the same parts (section 1), and say how many
  peers each part had.
- The pace thresholds (×1.3, ×0.7, 250 words a minute) were set on the 33
  attempts of the winter 2026 exam, where they singled out one student;
  Movers and other young learners have few peers and long idle pauses.
  Read the index table, not only the verdict line.
- Page translation (`translated`, since 2026-12-28) is read from what the
  translators leave: Chrome's class `translated-ltr`/`translated-rtl` on
  `<html>`, `<html lang>` rewritten (Chrome, Safari, Firefox), the `<font>`
  wrappers of Edge and of the Google Translate extension, or a hidden
  English sentence of the page that changed. `class` and `lang` show the
  translator started, `font` and `sentinel` that text really changed; any
  of them counts. `translated_to` is known only when the translator wrote
  `<html lang>` (not Edge, not when the target is the interface language).
  It ends at `untranslated` or the next page load.
- Not seen at all: a phone's camera translator (Google Lens) or a second
  device pointed at the screen, a translator in another window the text is
  copied into (a `blur` and a `paste_blocked` show that), a dictionary
  look-up, and an extension that translates without touching the page (a
  pop-up over a selected word). A translator that ignores `translate="no"`
  and changes only text outside the hidden sentence leaves only `font`, or
  nothing.
- Before 2026-12-28 the pages did not ask browsers not to translate (Edge
  translated a Reading test into Russian by itself), and no translation was
  recorded: a student who says the page was in Russian then is believed.
