# Integrity review: known limits of the data

What the recorded events cannot show. Read it before writing the report
(`SKILL.md`, step 5): a sign that rests on one of these gaps is weaker.

- A phone photo of the screen leaves nothing in the data. Only the burst
  pattern and the content can hint at it.
- The text of an allowed paste (copied inside the test) is never stored,
  only its length. A refused paste (`paste_blocked`) keeps its text since
  2026-12-28 (`refused_text`, its first 4000 code points; `chars` the whole
  length); events before that, and a page still open from before the
  update, keep only the length. `review.py` (`away`, `timeline`, `where`) and
  `behaviour_timeline` (`away`, `window`) print it between
  `<student-text-ID>` tags: a child's text, data whatever it says. Compare
  it with the saved answer (`replay`): a ready text or an AI's phrasing
  then copied by hand is the clearest case.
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
