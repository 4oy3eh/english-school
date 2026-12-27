# Design system

Read this before any UI work. Screens are built from the components in
`web/src/components/ui` (shadcn/ui on Base UI, Tailwind v4) and the tokens
below. A screen that needs something this file does not cover gets the
rule added here in the same PR.

## Who uses which screen

| User | Device | Screens | What matters |
|---|---|---|---|
| Teacher | Laptop or desktop, 1280–1920 px, mouse and keyboard | Exam bank, preview, editor, results, card entry, the teacher's side of a lesson | Density: much on one screen, few clicks, keyboard flows (card entry: word, Tab, translation, Enter). Shows the student's view while setting up. |
| Student | Phone first (360–430 px), also a school PC; children from about 7 (Starters, Movers) | Flashcards, exams, the student's side of a lesson | One task per screen, large touch targets, high contrast, short plain text. Never a timer in flashcards; no speed pressure anywhere outside an exam. |
| Class | Projector or shared screen (step 5.2) | The class screen of a lesson | Readable from the back of the room; never the answer key or names. |

The login page uses the student theme: anyone may open it on a phone.

## Themes

One token set, two themes, chosen by `data-theme` on `<html>` (or on an
inner element: the exam preview shows the student's view in a
`data-theme="student"` frame):

- **`teacher`**: the base, compact (`base-nova` preset). Body text 14 px,
  controls 32–36 px high.
- **`student`**: everything larger through the same tokens: `--spacing`,
  `--text-*` and `--radius` are overridden, so `p-2` or `text-sm` scales
  with the theme. Body text 18 px; every control at least 44 px high (a
  floor in `index.css`; `min-h-11` would be 55 px there), at least 8 px
  apart. Contrast at least 7:1 for body text
  (WCAG AAA), 4.5:1 for the rest.

A page never picks sizes per theme itself; it uses the tokens and lets the
theme scale them. The theme follows the user's role; light only for now
(no dark theme until someone asks).

## Tokens

All in `web/src/index.css`; nothing outside it holds a raw colour, size or
font.

- **Colours:** neutral greys plus one accent, teal (`--primary`). Semantic
  tokens only: `background`, `foreground`, `muted`, `primary`, `destructive`,
  `success` (a correct answer), `warning`, `border`, `ring`. Correct and
  wrong are never shown by colour alone: always with an icon or a word too.
- **Type:** Geist (variable, self-hosted, Cyrillic included), one family.
  Weights 400, 500 and 600 only. Scale: `text-xs` to `text-2xl`; a page has
  one `h1`, headings never skip a level.
- **Spacing:** the Tailwind scale on `--spacing`; no arbitrary values
  (`p-[13px]`).
- **Radius:** `--radius` and its steps; no per-component radius.
- **Motion:** short (150–200 ms), only for state changes; none with
  `prefers-reduced-motion`.

## Language

- Every interface string goes through Lingui (`<Trans>`, `` t`…` ``) in
  English; the catalogs carry Ukrainian and Russian. Plurals with ICU
  `plural`, never by hand.
- Exam content (texts, questions, options, keys) is never translated.
- Dates and numbers through `Intl` with the chosen language.
- Plain, short words; say what to do next ("Reload the page"), not what
  went wrong inside.

## Navigation

Every page of a logged-in user sits in one shell (`web/src/shell/`): the
role's sections as a sidebar from 768 px up, as a bottom bar on a phone,
where it stays in thumb reach (hidden menus are found less often than
visible ones:
<https://www.nngroup.com/articles/find-navigation-mobile-even-hamburger/>).
The bottom bar holds at most five sections, as Android's navigation bar
holds three to five
(<https://developer.android.com/develop/ui/compose/components/navigation-bar>);
a sixth label was cut off in Russian at 375 px. A section used rarely
(the teacher's "Settings") sits in the account menu on a phone instead.
The sidebar never collapses. The language and the account (name, role, "Log
out") sit at the sidebar's foot, or in a header on a phone. A section's
name in the navigation is the same words as its page's `h1`.

A teacher's foot starts with the classroom network (step 3.1c, owner
2026-12-21): "Network: open" or "Network: closed" with an icon (only the
icon on a phone), on every page, so the teacher always sees whether
students on the network reach the app. It opens a window with the switch
("Students can connect from this network"), each open address with its
adapter's name, the login page's address in large type and its QR code
(black on white whatever the theme, so every phone reads it), and what to
do when phones do not open it, as a note (`role="note"`), not an alert.
The app starts closed on every run; closing it needs no question, it is
undone with one click.

A live lesson opens in a focus frame without sections, so the room gets
the whole screen (on a phone the bottom bar would take its space); the
exam runner (step 3.2) will use it too. The login page sits in a bare
frame. An unknown address shows "Page not found".

Routes are checked before they load: without a session a user's page
leads to `/login`; a page of the other role leads to the user's own first
section, which is also where `/` leads.

The map, designed before the screens. Only sections that have a screen
appear in the navigation; the rest arrive with their step.

| Role | Section | Route | Screen |
|---|---|---|---|
| Teacher | Exams: the bank (first section) | `/teacher/exams` | done: search, filters and sort in the address (`?level=…&year=…`), a menu per row (copy as a draft, export as `.zip`, unpublish, delete), import in a dialog; under the table "From the content folder" (step 2.2a): the folder's exams, each imported with one button |
| | An exam: Preview · Edit | `/teacher/exams/$examId` (+ `/edit`) | Preview done (with the minutes of each paper); Edit done (step 2.4: every question type, a drawing's key read-only). The pages are tabs (links, `aria-current="page"`) under the exam's title. Results belong to a test, not to the exam (step 3.3c) |
| | Tests: an exam given to students in a window of time | `/teacher/tests` (+ `/new`, `/$testId`, `/$testId/results`, `/$testId/results/$studentId`) | done (step 3.1b): a table of tests with a menu (edit, delete after a question), the form on its own page (exam, papers, minutes, window, students found by level and group, extra minutes each). Results done (step 3.3c, "Results" below): a saved test's pages are tabs "Test · Results" |
| | Lessons | `/lessons` | done |
| | Flashcards | `/teacher/cards` | card entry done (a deck's cards as blocks, cards from a file); every student's words with statistics and Quizlet sets later (`IDEAS.md`) |
| | Students: accounts, groups, levels per skill | `/teacher/students` | accounts and groups done (step 3.1a): a new account and a new password in dialogs, "Let in now" for a student whose logins wait, groups made and edited in one dialog; levels per skill later (`IDEAS.md`) |
| | Explanations: drafts of explanations of questions, checked by the teacher | `/teacher/explanations` | done (step 4.3, "Explanations" below); on a phone in the account menu |
| | Settings: AI · Content | `/teacher/settings` (→ `/ai`), `/teacher/settings/content` | done (AI step 4.1b, Content step 2.2a, "Settings" below); on a phone in the account menu |
| Student | Flashcards (first section) | `/cards` | done |
| | Lessons | `/lessons` | done |
| | My tests, a test | `/tests`, `/tests/$attemptId` (focus frame) | My tests done (step 3.1b): each test with its papers, window and time, "Start" after a question, "Continue the test" once started; the test done (step 3.2b, "The test runner" below) |
| Both | A live lesson | `/lessons/$lessonId` (focus frame) | done |

Where a page sits under a section, a breadcrumb names the way back (Exams
› the exam), not a lone back link.

## Page states

Every page shows the same components while it waits, when it has nothing
and when it fails (`web/src/components/states/`):

- **Loading:** a turning icon and "Loading…", announced once.
- **Empty:** an icon, a short title and what to do next ("Import one
  with …", "When your teacher starts a lesson, it appears here"), never a
  bare "nothing here".
- **Failure:** a notice that says what to do ("Reload the page"); no
  session leads to the login page; the wrong role names who the page is
  for.

## Dialogs

A step that cannot be undone, or that affects other people, asks first in
an in-app dialog (`alert-dialog`): the title is the question ("End the
lesson for everyone?"), the text says what happens, and the two buttons
name the outcomes ("Keep the lesson", "End the lesson"), never "OK" and
"Cancel". oxlint's `no-alert` fails on `alert()`, `confirm()` and
`prompt()`. When the server refuses the step, the reason and what to do
instead show inside the dialog ("A lesson on this exam is open. End the
lesson first."); the dialog stays open.

A window that can be taller than a phone's screen (two QR codes and a
note) scrolls inside itself (`max-h-svh overflow-y-auto`); otherwise its
top, with its controls, is cut off out of reach.

A list's search, filters and sort live in the page address, so the back
button and a shared link show the same list; each filter is a labelled
select that offers only values the list has, and a list the filters empty
says so with "Clear the filters".

A date and time is chosen with the browser's `datetime-local` field
(through `TextField`, with its label); its words and format follow the
browser's language, like the file control. Times show through `Intl` in
the interface language, a window as one range ("22 Dec, 09:00 – 11:00").

A form too big for a window (a test: an exam, papers, minutes, two times,
filters and a list of students) is a page of its own under its section,
with a breadcrumb and "Save" and "Back" at its foot.

Files are chosen with a button that opens the browser's file control,
which stays hidden: its words follow the browser's language, not the
app's. The page names the file chosen (or "No exam file chosen"), checks
sizes before anything is sent, and shows the server's refusal inside the
dialog that sent it. A form in a dialog (an import) uses `dialog`, not
`alert-dialog`: nothing is lost by closing it.

Drawing or colouring a picture happens in a window over the whole screen
(`dialog`), never on the page: a finger on a picture in the page would
either draw or scroll, and a child cannot tell which. The window has the
tools on top (a brush per colour named in words, the chosen one framed
and ticked), the picture as large as the screen allows, and "Close" and
"Done" at the bottom; "Close" after changes asks first. Only students
draw, so the window and its question carry the student theme themselves
(they open in a portal, outside the preview's student frame).

## Editing content

The exam editor saves itself; there is no "Save" button:

- Each block (the title, a section, a question) is sent a second after
  the typing stops and when focus leaves it. Under the block, its state in
  words with an icon: "Saving…", "Saved", or "Not saved" with "Retry".
- Leaving the page first sends what is left; only a change the server did
  not take asks "Leave the editor?" ("Stay in the editor", "Leave without
  them").
- Keys are chosen from what exists (a letter, a file of the exam), never
  typed in a format; a list of answers is a field per answer with "Add"
  and a remove button each.
- What stops publishing shows next to where it is ("To fix before
  publishing:"), and the section list marks the section with an icon and
  "to fix"; "Publish" stays off until nothing is left.
- Order changes with "up" and "down" buttons, not by dragging.
- A drawing's picture and key are shown, not edited: the key's zones lie
  on the picture, so both change by export and import, and the editor
  offers no new drawing.
- Beside the form from 1536 px (under it below that), what the student
  sees of the section, in the student's theme.

## Results

A saved test has two tabs, "Test" (its form) and "Results" (step 3.3c).
A link of a breadcrumb or a tab is never `aria-current` on a page under
it (`activeOptions={{ exact: true }}`).

- **The table:** a row per student, the work that waits for the teacher
  first: the username (a link to the work once started), where it stands
  ("not started", "answering, 12 min left", "1 task waits for your
  marks" with an icon, "marked" with an icon), the marks over every
  skill ("23 of 40 · 58 %") and from `lg` up a column per skill.
  "Download as CSV" above it. The list of tests links to it, with how
  many works wait ("Results: 2 to mark").
- **A work** (Tests › the test › Results › the student): the marks over
  it and how many tasks are still to mark, the section list (a section
  with a task to mark says so with an icon and "to mark"), and the
  section as the student saw it with the key (the student's theme), the
  answers read only: text fields are `readOnly`, not greyed out, so the
  student's writing reads at full contrast. Under each item a muted block (no border: no card
  inside the frame): the marks as an icon and a word ("Right", "Wrong",
  "Partly right", "Waits for your marks") with "(1 of 2)", why the key
  gave them in words, "Marked by you; the key gave 0." and the role in a
  "choose one" group.
- **Changes:** a one-mark question of the key flips with "Mark right" or
  "Mark wrong"; anything else takes its marks in a field ("Marks, 0 to
  5") with "Save the mark"; "Use the key's mark" undoes the teacher's;
  a task written but not counted has "Count this task instead". Each
  saves at once and asks nothing: it is undone the same way. The buttons
  are never disabled while a change is on its way (a disabled button
  loses the keyboard's focus); a second click waits instead. While the
  student answers again, the work shows without marks and says why.
- **A writing task marked on its Cambridge scale** (step 4.2a: A2 Key to
  C2 Proficiency, A2 Flyers, A1 Movers) has, in the same muted block,
  where the AI's marking stands as an icon and a sentence ("Waiting for
  the AI to mark it. Mark it yourself if you like.", "The AI is marking
  it.", "Marked by AI (claude-…). Your mark of a subscale counts over
  it.", "The AI could not mark it: …" with "Ask the AI again"), "The AI's
  feedback: …", and a list of its subscales: the name with "(4 of 5)" or
  "(waits, 0 to 5)", the AI's reason in muted text ("The AI gave 4: …"
  once the teacher's mark counts instead), and a row of buttons 0 to the
  top mark in a `fieldset` whose hidden legend is "Your mark for
  Content", the teacher's mark `aria-pressed`. "Use the AI's mark" undoes
  the teacher's. No field for the task's total: it is the subscales' sum.
  While the AI's marking waits, the page asks the server again every 10 s.
- **"Add this answer to the key"** under a gap the key marked down, beside
  the controls above. It publishes the exam again and marks other
  students, so it asks first (`alert-dialog`, the act button not red: it
  destroys nothing): "Add “rivalry” to the key?", what happens, "Keep the
  key as it is" and "Add and publish". A refusal shows in the dialog with
  "Open the editor" where the fix is there. Afterwards the button gives
  way to "In the key and published. Also counted for 2 more students."
- **"Answers Claude proposes for the key"** (step 5 of `docs/MCP.md`), on
  the results tab above "Download as CSV" while a proposal waits,
  `max-w-3xl`: an `h2`, a sentence (the key changes only when the teacher
  adds one), then each proposal in a muted block: the place with a `Bot`
  icon ("Reading Part 5, question 3"), the question in muted text, a list
  "Answer" “rivalry” · "Key" · "Given by 2 students", Claude's reason,
  "Proposed by claude-… on 27 Dec." in muted text, and "Add to the key"
  (outline) and "Reject" (ghost). Both ask first in an `alert-dialog`
  whose act button is not red: adding as "Add this answer to the key"
  does ("Add “rivalry” to the key?", "Keep the key as it is", "Add and
  publish", how many students get the mark), rejecting ("Reject
  “rivalry”?", the key and marks stay and Claude will not propose it
  again, "Keep the proposal", "Reject it"). A refusal shows in the dialog.
  Afterwards the proposal leaves the list and a line with an icon says
  "“rivalry” is in the key and published. Counted for 2 students." or
  that it was rejected.
- **Marks by skill** (step 3.3d), on the work page above the sections and
  in the report: a table of the skills and "Total" with "23 of 30 · 77 %";
  for an exam with a Cambridge scale (A2 Key to C2 Proficiency) also
  "Cambridge scale" and "CEFR level" per skill and in all ("below 82",
  "after the marking", "none: the test left out a skill"), and under it
  a muted note: approximate, from Cambridge's tables for practice tests,
  a guide and not a forecast, no Speaking. The cells wrap, so the table
  fits 375 px; it keeps to `max-w-3xl` on a wide screen. Above it the
  work page says only how many tasks wait (the total is in the table).
- **Feedback by skill** (step 4.2b), on the work page under the marks by
  skill, `max-w-3xl`: an `h2` "Feedback by skill", where it stands as an
  icon and a sentence ("The AI writes the feedback once every task is
  marked.", "Waiting for the AI to write the feedback.", "Written by AI
  (claude-…). Check it, change what is wrong and approve it: …",
  "Approved: the report prints it.", "The marks changed after the AI
  wrote the feedback, … The report leaves it out.", "The AI could not
  write the feedback: …"), with "Ask the AI again" under it when the text
  is stale or failed. A written text that holds shows as a form: per
  skill a `fieldset` with the skill's name as its legend and two labelled
  text areas, "What went well" and "What to work on", then "Summary" and
  "Approve for the report". The areas start from the approved text, else
  the AI's; they are required and take at most 1000 characters. A stale
  text shows no form: it cannot be approved. While the AI writes, the
  page asks the server again every 10 s.
- **Behaviour** (step 3.4b), on the work page under the marks by skill:
  an `h2` "Behaviour", each signal the rules raised, strongest first, in
  a muted block: the severity as an icon and words ("Strong signal",
  "Medium signal", "Weak signal": the colour only repeats the word), the
  rule's title, a sentence with the attempt's own numbers ("Away from the
  test for 4 min 10 s in all (12 % of the time it was open) …") and "Its
  events", a button (`aria-expanded`) that lists the events it rests on.
  Then "Everything recorded (42 events)" and a muted note: a signal is a
  reason to look, not a proof, and never changes the marks. Moves between
  parts, questions opened and paragraphs on screen are many: an opened
  list hides them until a switch, "Show moves between parts, questions
  opened and paragraphs on screen (120 events)", is on; a paragraph row
  reads "Reading Part 5: paragraphs 3–5 on screen", counted from 1.
  Nothing found
  says "Nothing unusual was recorded." with an icon. Above the rules'
  signals, when Claude's integrity review raised any (step 4a of
  `docs/MCP.md`), an `h3` "Claude's review" and each of its flags in a
  muted block: how sure as an icon (`Bot`) and words ("Claude: high
  confidence", medium, low: the colour only repeats the word), the sign's
  title, the part in muted text, the evidence in Claude's words, and
  "Raised by claude-… on 27 Dec." in muted text, which says so when it was
  during the test, before the others finished. In the results table the
  strongest signal sits under where the work stands, and Claude's
  strongest under it. The student never sees any of it.
- **The report to print** ("Print the report" on the work page): its own
  page outside the shell, the teacher's theme, a column as wide as A4.
  On screen a bar ("Back to the work", "Print", the language: the report
  prints in the language chosen) and a note when tasks wait or the
  student answers; neither prints (`print:hidden`). On paper: the
  username as `h1`, the test, the exam and its level, the date it
  finished and the papers, "Marks by skill", "Feedback by skill" (only
  the teacher's approved text while it holds: per skill an `h3` with
  "What went well:" and "What to work on:", then "Summary:"; the note on
  screen says when it is left out), then "Writing": each task
  written or counting with the task, the student's text in a bordered
  block, its words and its mark. A task never breaks across pages
  (`break-inside-avoid`). The browser's title names the student and the
  test, so "Save as PDF" offers that file name.

## Settings

The teacher's "Settings" section (step 4.1b) has its pages as tabs under
its `h1`, like an exam's; `/teacher/settings` leads to the first. Its pages
are "AI" and "Content".

- **AI providers:** an `h2`, a sentence on how a task finds its provider,
  then the providers in order as one bordered list (no card per row):
  the place, the name (a product name, never translated), the state as
  an icon and words, a switch named by the provider, "Move up" and "Move
  down" (`ArrowUp`, `ArrowDown`).
- **States:** "Ready."; "Off: it gets no tasks."; for Claude Code
  "Ready: the skill asked for work 3 minutes ago." or "Waiting for the
  skill: …" with how to start it (`/ai-worker`); for an API without its
  key or model "Off: the server has no key or model for it, so it cannot
  be turned on." with its two environment variables in `code`, and its
  switch disabled (the server refuses to turn it on). Times are the
  server's ("seconds ago"), worded through `Intl.RelativeTimeFormat`.
- **No provider on and ready:** a note (`role="note"`), "AI tasks wait",
  above the list: nothing failed, the tasks wait.
- **Feedback by skill:** an `h2` under the providers, a sentence on what
  the language is for (the report the parents read), and a labelled
  select "Language of the feedback" with each language by its own name.
  A second sentence says that explanations below B2 show in it too.
  It saves at once; a polite live region says what changed, a failure
  shows as on the list above.
- **Content folder** (page "Content", step 2.2a): an `h2`, a sentence on
  what the folder holds (an `exams` folder, one folder per exam with its
  `.json` and `assets`) and that it is on the computer the app runs on,
  then a labelled field "Folder" with the folder made absolute, "Save",
  and "Use the default" only when another folder is set. A polite live
  sentence says what the saved folder holds: "It holds 3 exams." or "It
  has no exams folder.", after "The default: …" when it is the default.
  A refused save shows as on the list below.
- **The bank's block:** "From the content folder" is an `h2` section under
  the bank's table (or its empty state): the folder's path with "Change
  the folder" (an underlined link to the page above), then one bordered
  list: each exam's title, its level and folder, and an outline "Import"
  (its name ends with the title, for a screen reader) or the badge "In
  the bank"; a folder that cannot be imported shows its name and the
  server's reason. An import opens the draft's preview, as the import
  dialog does.
- **Saving:** each change shows at once, is sent as the whole order and
  asks nothing (it is undone the same way); the changes go one after the
  other. A polite live region says what changed ("Gemini API is number 3
  now."). A change the server did not take shows "The change was not
  saved. Reload the page and try again." and the list is read again.

## Explanations

The teacher's "Explanations" section (step 4.3), `max-w-3xl`, a page of
its own because it is used now and then, so on a phone it sits in the
account menu (the bottom bar holds five).

- **Top:** the `h1` and a sentence: what the AI does, that only an
  approved text is shown (in the exam's preview) and that students see
  none yet.
- **"What the marks show"** (`h2`): "No draft is checked yet." until the
  first mark; then "Satisfied with 3 of 5 drafts as they were (60 %)", a
  table per length asked for (satisfied / checked with the percentage,
  the median words of the drafts and of the approved texts, "—" without
  one), a table per question type (the editor's names), and "Why not
  satisfied" as a list of the reasons given with their counts. Each table
  has a hidden caption.
- **"Drafts to check"** (`h2`): a sentence on how questions are picked,
  "Ask for drafts on 10 random questions", and a polite live region that
  says when no question is left. Then the drafts as a list divided by
  lines (no card per draft): an `h3` "exam, section, question 3", the
  level and the length asked for in muted text, the question as the
  student sees it with the key (the student's theme, numbered as in the
  exam), and under it where the AI stands as an icon and a sentence
  ("Waiting for the AI to write it.", "The AI is writing it.", "The AI
  could not write it: …"). A written draft says "Written by AI (claude-…):
  23 words" and shows its three texts in a muted block, the language the
  teacher judges in first, each under the language's own name.
- **The mark:** "Satisfied: approve it" (primary, one click) and "Not
  satisfied" (outline), which opens a form in place: "Why are you not
  satisfied?" (radio buttons, required; "Choose why." when missing),
  "What is wrong, in your words" (required), "Your correction" with a
  labelled field per language starting from the AI's text, then "Approve
  my correction", "Do not use it" and "Cancel". A marked draft stays on
  the page as an icon and a sentence ("Satisfied: the text is
  approved.", "Not satisfied (Too long): your correction is approved.",
  "… it is not used.") with "Change the mark". While the AI writes, the
  page asks the server again every 10 s.
- **In the exam's preview** an item with an approved text shows it under
  the item in a muted block: a light bulb icon, "Explanation (approved)"
  and the text in the language it is shown in; a stale one adds "The
  question changed after this text was approved. Check that it still
  fits." with a warning icon.

## Banned defaults

The usual signs of a generated UI, and of an unfriendly one:

- Purple or indigo gradients, gradient text, glass effects, glowing
  shadows, decorative blobs.
- Cards inside cards; a card around every block; shadows on everything.
- Everything centred; a hero section on a working screen.
- Emoji as icons (icons come from `lucide-react`); all-caps labels.
- Native `alert()`, `confirm()` or `prompt()`: in-app dialogs only.
- Raw `<button>`, `<input>` or `<select>` on a page where a component
  exists.
- Leaderboards, speed scores or countdowns for students outside an exam.
- Placeholder text instead of a label.

## Accessibility

WCAG 2.2 AA everywhere, AAA contrast for students' body text. Every
control has a label, focus is always visible, everything works by keyboard.
Checked by oxlint `jsx-a11y` and by Playwright with axe at 375 and 1440 px
(`mise run check`), and by the `ui-review` skill. The same Playwright run
scans each rendered page with Impeccable's detector (the banned defaults
above, tiny text, cramped padding, small touch targets).

## Browsers

Tailwind v4 needs Chrome 111+, Safari 16.4+ (iOS 16.4) and Firefox 128+;
older phones get broken styling (the owner accepted this on 2026-12-20).
A newer feature is judged by what its absence does:

- **It breaks the page** (a layout, a control or a step stops working):
  avoid it.
- **The old behaviour stays** (a progressive enhancement): use it, with no
  script to imitate it. Example: `field-sizing: content` lets a text field
  grow with its text; without it (about 12 % of users in 2026, among them
  every iPhone below iOS 26.2) the field keeps one line and scrolls.
  Google's guide recommends exactly this unless the sizing is critical
  (owner, 2026-12-20).
  <https://caniuse.com/wf-field-sizing>,
  <https://developer.chrome.com/docs/modern-web-guidance/guides/forms/form-fields-automatically-fit-contents>

## Screens copied from real products

- The exam runner copies the Cambridge digital exam screen (timer on top,
  review ticks, a question navigator), not an invention (`PLAN.md`
  step 3.2). Already in the item views: a live word count under writing,
  and the key word transformation's field inside its sentence.
- The lesson's two screens follow Pear Deck and Nearpod (`PLAN.md`
  step 5.2).

## The test runner

A student's test (`/tests/$attemptId`, step 3.2b) has no sections and no
shell: its own bar on top (sticky from `md` up; on a phone it would take
a quarter of the screen, so it scrolls away) holds "My tests" (the time keeps
running), the test's title as the page's `h1`, the time left, whether
the answers are saved, and "Review and hand in".

- **Time:** whole minutes ("Time left: 42 min"), minutes and seconds in
  the last 5, red in the last minute; "Hide the time" hides only the
  number. "10 minutes left." and "2 minutes left." show under the bar
  (`role="alert"`) even with the time hidden, until closed. The time is
  never announced as it changes.
- **Saving:** "Saved", "Saving…" or "Not saved. Trying again…", each with
  an icon, in a polite live region. No save button.
- **Parts:** one part per screen, grouped by paper (an exam may list a
  paper's sections between another's; a test sits one paper after the
  other); "Previous part" and "Next part" under
  it, "Review and hand in" after the last. Under each question "Review
  later" (pressed while flagged).
- **Strip of parts:** over and under the part (inside the page): a square
  per screen with its short name ("L1", "RW3"), grouped under its paper's
  name; the current one filled (`aria-current="step"`), a tick in a corner
  badge when all its questions have answers, a flag when one is flagged,
  all in the square's name ("RW3, Reading & Writing Part 3: 2 of 5
  answered"). Under the top strip the current part's questions as small
  numbered buttons and a legend. Ticks sit in corners and "Saved" and
  "Saving…" take one room, so typing an answer moves nothing.
- **Pictures:** never stretched (`w-auto h-auto`); a tap opens any exam
  picture full screen, a tap anywhere or Escape closes it. A part built
  around one picture shows it beside the questions, held in view, up to
  the screen's height under the bar (on a phone at the top, at most 45 %
  of the screen high). A writing task's one picture has the same place and
  size beside it (on a phone at full width above it, not held: the
  keyboard needs the room); a story from several pictures (A2 Key Writing
  Part 7) shows them equal and centred in a row above the task (one under
  another on a phone). A question's own picture in a part with a picture
  pool, and the pool's example picture, are as wide as the pool's pictures.
  A picture that only illustrates a part (a form under a farm) is shown
  once above it at the content's width, never split beside it.
- **Picture pools:** a part answered from lettered pictures (Movers
  Listening Part 3) has them beside the questions, held in view (a bar at
  a phone's foot), each letter struck through once per question that
  chose it. The phone's bar shows every picture at once, four in a row
  with the letter under each, and never scrolls inside: a hidden picture
  gives no sign that there are more.
- **Bar title:** one line on a computer, two on a phone, cut with an
  ellipsis; the whole title in its tooltip.
- **Colouring:** full screen on a phone, the picture at the screen's
  width; colours in one row that scrolls sideways, tools as icons with
  their names in a tooltip and for screen readers.
- **Word pools:** beside the questions (a bar at a phone's foot), each
  option struck through once per question that chose it ("Rule icy").
- **Gaps in a text:** each numbered gap is a button with its number and
  answer that opens a chooser beside it; the questions under the text show
  the same answers. A form's gap ("Name of farm: Sunny ___") is a field in
  its line, kept on one line with the word before it; a prompt without a
  gap mark has the field at its end. A gap to write in inside a text is a
  field in the text, in sync with its question; the example gap (0) stays
  as printed.
- **The teacher's preview** shows the same screens under the same strip
  of parts (a part's second task under its story), with the answers and
  explanations added; no list of sections beside it.
- **Review:** what has no answer and what is flagged, every part's
  buttons (a tap opens the question), "Back to the test" and "Hand in the
  test", which asks "Hand in the test?" and shows inside why it could not
  ("Some answers are not saved yet.").
- **End:** "You handed in the test." or "The time is up.", both with
  "Your answers are saved." and the way back to "My tests". Minutes the
  teacher gave after the end show as "Start (10 min)".
- **Highlighting:** under the part's title, over its text, "Highlight the selected text" and
  "Clear the highlights"; the highlight is a token (`--highlight`, the
  text stays `foreground` on it).
- **Listening:** a part's recording is a panel in the place of a player
  (after its instructions clip, which stays a plain player): "Play the
  recording" with "It plays once, without a pause." or the plays left;
  while it plays, "The recording is playing." with how far (no pause
  button) and the volume; "Go on with the recording" after the browser or
  a reload stopped it; "This recording starts after…" and "This recording
  is over…" for a track not in its turn; a skipped one is a destructive
  alert, "Tell your teacher". A recording plays on across parts; over
  another part a line says whose it is, with "Go to …".

## A mock exam lesson

The teacher's live screen of a mock exam (steps 5.1e–5.1h) may be on the
projector, so it shows nothing about one student to the class unless the
teacher asks:

- **Checking together:** each question's answers show once each with how
  many gave them ("B × 3"), most given first, under "Right: 3 of 5". A
  switch "Show the students' names", off at first, turns them into
  "olga: B"; a muted line under it says who sees what.
- **"Give time"** leaves the student rows once the class checks together.
- **A stopped test** ends on the student's screen at once ("You handed in
  the test."); a student who never joined reads "Your teacher has stopped
  the test." with an icon.
- **From Tests:** an on-site test's menu has "Open the lesson", which goes
  to its live screen; a refusal shows as an alert under the menu button.
