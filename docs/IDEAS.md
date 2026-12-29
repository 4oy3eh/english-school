# Ideas

Product ideas from the school's owner, written down when they come up, so
progress on them can be reported publicly. An idea is not a decision: what
gets built, and why, is in `DECISIONS.md`. Ideas about how students learn are
checked against research before they are built.

Status: **idea** (written down), **researching**, **planned** (has a step or
a date), **in progress**, **done**, **dropped** (with the reason).

## Flashcards and vocabulary practice

| Idea | Status | Notes |
|---|---|---|
| Typed answers checked by the server | done | Trial step 4. The student types the translation; case and extra spaces are ignored. |
| Response time measured to the first correct letter | done | Trial step 4. Time to submit is kept too, so both measures can be compared on real data later. |
| Practice one topic or the whole pool | done | Trial step 4: a deck is a topic; the student studies one deck or all their cards at once. |
| Surprise cards from outside the topic | idea | While studying a topic, a random card from the student's whole pool shows up, as a small game event, to check older words. |
| Speech-to-text answers | idea | For students who prefer to say the word instead of typing it. |
| Accept answers with a small typo | idea | A separate option on top of exact checking. |
| Exercise types beyond cards | researching | Matching pairs, putting the word into a sentence, choosing from options, and others familiar from Quizlet. Which types to give, in what mix and order, should follow what research says works best. The owner marks a full Quizlet replacement as important on its own. |
| Find out what helps each student remember words long term | researching | A fixed outcome measure (like a golden evaluation set) used for every comparison, randomised assignment of exercise types, and a statistical test that a difference is not luck. |

## Creating cards

| Idea | Status | Notes |
|---|---|---|
| Quick card entry for the teacher | done | Trial step 4: word, Tab, translation, Enter, and the next card. |
| A card as one block, like Quizlet | planned | Word and translation one under the other in one block, small labels, on every screen width; "+ Card" under the last card (`PLAN.md` step 1.3). |
| Cards from a file | planned | A text file, word and translation separated by a tab, one card per line; an AI can write it. Preview, then the teacher confirms (`PLAN.md` step 1.3). |
| A deck as a text file | idea | Every deck can be opened as such a file and edited quickly line by line, one pair per line. Mostly for an admin: waits for the admin role. |
| Creating cards during a live lesson | idea | Fits the lesson room (trial step 5). It has to be quick enough not to interrupt the lesson. |
| Cards generated from a lesson | idea | Generated cards go through draft, preview and approval like all generated content. |
| Generation that learns from the teacher | idea | Learns which words a teacher picks for a given level and topic, and suggests cards the same way. |

## Lessons and homework

| Idea | Status | Notes |
|---|---|---|
| A lesson runs on a Cambridge exam | done | Trial steps 5a (exams imported, previewed, published) and 5b (the live room: the teacher jumps between parts, the recording plays for everyone, no timer). |
| Answer together or each alone in a lesson | done | Trial step 5b: the teacher chooses when starting. Alone is a mock exam whose answers the class then checks together. |
| Students move through a mock exam at their own pace | planned | In step 5b the whole room sees one section; a real mock exam may need each student on their own part, and the exam timer of domain rule 2. |
| A lesson runs a full or a partial mock exam | planned | The teacher picks the whole exam or some of its parts. |
| Answer in turn in a live lesson | planned | Students answer one by one; after each answer the class discusses it together. Part of the "together" mode (`PLAN.md` step 5.2). |
| Explanations of answers | in progress | Drafted by AI, approved by the teacher; first on random items to learn their length and accuracy (`PLAN.md` step 4.3, built 2026-12-23), then at breakpoints, then live in a lesson. Students see them only in homework, never during an exam (owner, 2026-12-23). Stored in English, Ukrainian and Russian; from B2 up always shown in English. |
| A detailed review page for each student | in progress | After a test, one page addressed to the student: their level on the Cambridge scale and what was missing, where the time went, each mistake with the trap behind it and a one-line lifehack, Writing subscale by subscale, three main tips (owner, 2026-12-28). The `student-review` skill builds it today; an agent doing it through MCP, with the teacher approving a page before the student sees it in the app, is planned (`MCP.md`, group F). |
| Explanations of listening and picture questions | idea | Listening through the recording's transcript (a VTT file, then the text is analysed); pictures through Claude Code, which can see them (owner, 2026-12-23). Until then step 4.3 leaves both out. |
| The lesson room as a shared document | idea | Like a shared Google Doc or whiteboard: everyone in the room can write, but what each person may do depends on their role. The teacher gives and takes away rights during the lesson; an admin (or a teacher) sets default rights in a panel, so it happens automatically. Needs an admin role, which does not exist yet. |
| Draw the key of a drawing on its picture | idea | The editor (step 2.4c) changes a drawing's task, picture and marks; its key (zones, lines) is shown but changed through export and import. A tool to mark the zones and lines on the picture itself would replace that (owner, 2026-12-21). |
| Exam and online lesson as separate things | planned | An exam is taken alone and graded; a lesson is run by a teacher. The old version only had exams. |

## Exams and grading

| Idea | Status | Notes |
|---|---|---|
| Speaking marked from a transcript | idea | A speaking test's recording is turned into a transcript (a VTT file); the AI marks it against the Cambridge speaking criteria (owner, 2026-12-22). The marking has to be sound, not just a number. |
| Reading and listening texts by level for lessons | idea | Texts on many topics, sorted by level, for lessons rather than exams: for example TOEFL Reading, with 100+ varied academic passages that suit C1 and C2 students. Later they serve as eval templates for generating similar texts (owner, 2026-12-23). Check each source's licence before it enters the product. |
| Practice tests from a Longman CAE iTest CD (2007) | idea | Two old-format C1 Advanced tests (before 2015: Reading and Use of English as separate papers) as XML with keys and MP3s, no transcripts. Its licence allows one computer and use with a class, but no derivative product, so it may only be converted for the school's own use and kept in the private content repository, never in this public one (2026-12-23). The disc's tests (XML, MP3s) are in the private content repository, `sources/longman-cae-itest-2007/`, not converted yet (2026-12-25). |
| Student history from the teacher's ChatGPT | waiting for the owner | A prompt pasted into each class's project answers with one JSON per student (level, words, topics, tasks, typical mistakes); it is `students/PROMPT.md` in the private content repository. The owner brings the first class's answer; then the other classes, then import and generation are planned (2026-12-25). |
| Accepted answers prepared once, when the exam is made | idea | While an exam is taken from a PDF, an AI skill lists every answer to an open gap that should also count (synonyms, other forms); the teacher approves the list once, and grading then only compares with the key, no AI per student and no "not in key" waiting for anyone (owner, 2026-12-22). Cheap in tokens: once per exam, not per answer. |

## Understanding each student

| Idea | Status | Notes |
|---|---|---|
| Groups of students | done | Step 3.1a: the teacher's Students section, groups shared by the school. A teacher puts students into groups (several students per group); a group has a name and a level. Exams and lessons can then be given to a whole group (`PLAN.md` step 3.1 already assigns to groups). Starting a lesson: level filter → group → its students (`PLAN.md` step 5.1). |
| A level per student and per skill | idea | Each student has an overall English level, split by skill: vocabulary, speaking, listening, reading and writing. Shown in the teacher's "Students" section. |
| The teacher's view of flashcards | idea | For the teacher, "Flashcards" is not practice: it shows every student's words with statistics per word, and is where Quizlet sets are added. |
| Pace reader | idea | Watches a student's flow through a task: where they slow down, hesitate, go back or loop on the same thing, to find the "breakpoints" where it gets hard. |
| Help at the breakpoints | idea | From the breakpoints found: hints, and flashcards for the student's spaced repetition. Generated hints and cards are approved like all generated content. |

## Feedback from students

| Idea | Status | Notes |
|---|---|---|
| Report a problem right on the page | idea | A student marks an error, something unclear or a remark about the app, a text or a task, in place and in a few clicks: select it, a key combination, "Report", then explain what is wrong (required: the developer will not guess). It reaches the developers at once, so it is fixed quickly. Extends the bug-flag hotkey in the roadmap. |
| Tell the student it was fixed | idea | The developer decides whether a report is valid and fixes it; the account that sent it then gets a notification with a thank-you and a link to see what changed: the new result (owner, 2026-12-23). |
| Generated tasks modelled on a real exam task | in progress | Claude writes the short tasks of a test (words and grammar in context) on what the class learnt, mixed with real Cambridge texts; the teacher approves each test, nothing is published automatically (owner, 2026-12-24). Generation inside the app, on a topic the teacher picks, still needs an eval with a golden set and a quick satisfied / unsatisfied review. The teacher prefers real texts written by people, so the long texts stay Cambridge ones. |
| Lesson mistakes become homework cards | idea | Suggested cards go to the teacher for approval, then into the student's spaced repetition. |
| Feedback to the teacher on each student's problems | idea | Which words and which grammar rules cause trouble, from lessons and homework. |
| Homework as one place | idea | Grammar, Cambridge exams and flashcards stay separate kinds of work under one "Homework" heading. |

## Running the platform

| Idea | Status | Notes |
|---|---|---|
| One exe for a teacher's Windows PC | done | Trial step 6: double-click, the browser opens, Postgres and the app are inside; closing the window stops it. |
| The same for macOS | idea | Wanted later; how (an app bundle, signing) is not decided yet. |
| IQ tests | planned | Ported from the old version as their own stage (`PLAN.md` stage 6). |
| Integrity analysis by Claude Code | done | The `integrity-review` skill (2026-12-25): Claude exports the attempts' behaviour events read-only, rebuilds each timeline, compares the student with the peers on the same test and reports each sign with a confidence level. No LLM key in the app for this. |
| The text of a refused paste in the logs | in progress | Owner, 2026-12-28: a paste from outside stays refused, and its text is kept for the integrity review (the first 4000 characters), shown only to teachers and to Claude Code. Draft PR `feat/refused-paste-text`. |
| The browser's page translation blocked and recorded | in progress | Owner, 2026-12-28, after Edge translated a Reading test into Russian by itself: the pages ask every translator not to translate them, and a translation that still happens is recorded with its end, so the integrity review annuls the answers given meanwhile. Draft PR `feat/block-page-translation`. |
| How a phone's keyboard wrote the answer | in progress | Owner, 2026-12-28: words from the keyboard's suggestions, swipe, autocorrect, dictation, its translator or clipboard are cheating in Writing and word formation. The fields ask the keyboard for no suggestions or autocorrect; each field counts inputs of one letter, of a word, of a phrase and replacements; a keyboard's text of 12+ characters from outside is refused like a paste. Draft PR `feat/keyboard-input-stats`. |
| An MCP server for Claude Code | planned | Owner, 2026-12-25; the spec is being written in `docs/MCP.md` (2026-12-26). The app's AI jobs, results, marks and integrity exports as MCP tools, so Claude Code calls them directly instead of curl requests with a token and SQL over ssh: fewer steps, no quoting, likely faster. |
| A personal notification to a student during a test or lesson | idea | Owner, 2026-12-28: a small pop-up on one student's page, like a phone notification, that hides itself after a few seconds and never blocks the test (no modal, no focus taken, the timer untouched), to inform or warn ("do not leave the page", "only one of the two Part 2 questions"). Sent by the teacher or by Claude through MCP (`notify_student`, proposed in `docs/MCP.md`): the owner approves the text first, every notification is journalled for a later integrity review, and a test page needs a live channel. |
| Feedback in the student's own language | idea | Owner, 2026-12-27: the AI writes a student's feedback in the language the student chose. Today the interface language is kept only in the browser (`localStorage`) and the feedback language is one setting for the whole school (`school_settings.feedback_language`, English by default): the student's language has to be stored on the server first. |
| Logins from the student's name | idea | Owner, 2026-12-27: a latin login `name.surname` made from the name and surname, so each student signs in with their own password and can change it in their settings. |
| Exams from PDF by Claude Code | idea | PDF + answer key + audio → a draft exam, done by hand with Claude Code today; made into a skill. |

Added 2026-12-18; lessons and homework added 2026-12-19, lesson modes the same day; running the platform 2026-12-19; lesson kinds, understanding each student and feedback from students 2026-12-20; groups, levels per skill, the teacher's view of flashcards and the shared lesson room the same day; explanations, listening and picture questions, reading texts by level and the CAE CD 2026-12-23.
