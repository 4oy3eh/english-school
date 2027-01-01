# English School

A platform for one real language school: Cambridge-format exams, live
lessons run as mock exams, flashcards with spaced repetition and per-student
results. It is also a research project on bringing AI into a school's daily
work, and a portfolio; it is not for sale. The school's winter exam of
December 2026, from young learners to C1 Advanced, ran on it. The teacher
runs the school; Claude Code helps, checking every attempt end to end
through the app's own MCP server and leaving the decisions to people.

This is the second iteration. The first, in Python, is public as
[english-exam-platform](https://github.com/4oy3eh/english-exam-platform).

> [!IMPORTANT]
> **Winter exam 2026, in numbers.** 32 students caught cheating, each with
> the evidence: 13 at A2 Key, 6 at B1 Preliminary, 12 at B2 First and 1 at
> C1 Advanced. 47 reviewed cases became 40 written rules and 21 automatic
> signs in the app. Only the cheated answers or parts were annulled; the
> honest parts kept their marks. ([How](#catching-cheating) ·
> [the most inventive cases](docs/CHEATING-CASES.md))

| At a glance | |
|---|---|
| Users | One school: a teacher at a desktop, students from about 7 years old on phones |
| Stack | Rust (Axum, Tokio, sqlx), PostgreSQL, React + TypeScript (strict), Vite |
| Runs as | One Windows exe on the teacher's PC with Postgres inside; the same build ran on a rented server for the exam |
| AI | Claude Code works the app through 30 MCP tools: Writing marks, answers missing from the key, the cheating review, feedback, reports to parents, per-student review pages |
| Built by | One developer directing Claude Code through a small written harness: rules, skills, a strict quality gate and agents that build whole steps alone ([how](#the-harness-how-claude-code-helps-build-and-run-the-school)) |

## What this project shows

| Skill | Where to look |
|---|---|
| Agent harness design | [The harness](#the-harness-how-claude-code-helps-build-and-run-the-school): one contract for every session, permissions per tool, a gate the agent cannot bypass |
| MCP server design | [MCP server](#mcp-server-the-app-as-tools-for-claude): goal-shaped tools, levels of trust, undo, loopback only |
| Autonomous AI pipelines | [Checking pipeline](#the-checking-pipeline-skills-over-mcp): the human makes decisions only |
| Turning expert judgement into code | [How the skills were made](#how-the-skills-were-made-from-real-cases-to-rules-to-code): 47 cases → 40 rules → 21 signs |
| LLM cost engineering | [Token economy](#token-economy): 34× fewer tokens for the cheating screen, measured on the real exam |
| Data analysis | Reading speed against a native reader, chance of guessing, peers as the baseline ([Catching cheating](#catching-cheating)) |
| Rust backend and quality | [Engineering](#engineering-highlights): compile-time SQL, pedantic clippy, end-to-end tests, a self-restoring exe |
| Product and ethics | Evidence, never "100%"; students' data never leaves the private repository; nothing reaches a student unapproved |

Contents: [Iteration 1](#iteration-1-python-and-why-it-was-rewritten) ·
[For the school](#what-it-does-for-the-school) ·
[Harness](#the-harness-how-claude-code-helps-build-and-run-the-school) ·
[MCP](#mcp-server-the-app-as-tools-for-claude) ·
[Pipeline](#the-checking-pipeline-skills-over-mcp) ·
[Cheating](#catching-cheating) ·
[Skills from cases](#how-the-skills-were-made-from-real-cases-to-rules-to-code) ·
[Tokens](#token-economy) ·
[Weak spots](#finding-weak-spots-and-what-to-study) ·
[Engineering](#engineering-highlights) ·
[Status](#status-and-roadmap) · [Run it](#run-it)

## Iteration 1 (Python) and why it was rewritten

The first version (June–December 2026, Python 3.12, FastAPI, SQLAlchemy,
SQLite on the teacher's PC, vanilla JavaScript) replaced paper exams at the
school: every student took a Cambridge-format exam (Young Learners to C2) on
their own device, objective items were graded on submit, an LLM (Gemini)
marked Writing and wrote feedback by skill, a rule engine turned browser
telemetry into integrity flags, and an IQ test family ran on the same
engine. Its README reports that it replaced a week or more of hand marking
each semester.

Running it for real showed where it broke. From an audit of its code and
changelog ([PLAN.md, "What the old version taught us"](docs/PLAN.md#what-the-old-version-taught-us)):

| Problem in iteration 1 | Rule in iteration 2 |
|---|---|
| Three renderers (runner, review, editor): the preview was not what students saw | One component tree; the preview is the student's view plus answers |
| No student identity: names retyped, PIN cards printed for every exam, PIN lockouts | Student accounts and groups; every attempt belongs to a student |
| Listening reworked five times: a stuck track froze later parts | Listening is a server-side state machine, tested before its UI |
| Attempts stuck "grading", the LLM paid twice | Grading is an idempotent job per attempt, committed before the response |
| An exam day needed `.env`, a tunnel with a new URL, manual backups | One exe, classroom network with a QR code, automatic backups |
| A "typo fix" on published content changed the key of taken attempts | Content versions; an attempt points to the version it was taken on |
| An LLM verdict on cheating inside the app: false flags, the API key leaking into logs | Telemetry and deterministic rules in the app; the deep review by Claude Code outside it |
| 140 functions and 30–40 globals per JS file, logic written twice | Typed modules, API types generated from the server |

**Why Rust and TypeScript rather than more Python** (recorded in
[DECISIONS.md, "Stack"](docs/DECISIONS.md#stack)). These are business
reasons for a school with one developer and AI-written code:

- **The compiler checks the AI's work.** Rust's type system, sqlx's
  compile-time SQL checks against the schema and TypeScript `strict` with
  `noUncheckedIndexedAccess` catch the agent's mistakes before a test runs.
  Java/Spring was rejected for runtime "magic" the compiler does not catch.
- **One API contract end to end.** The server's OpenAPI document (utoipa)
  generates the web client (orval, TanStack Query); the gate fails when they
  drift.
- **One file for the teacher.** A Windows exe with Postgres and the web
  app inside: double-click, the browser opens; no Docker, no Python install,
  no tunnel. Postgres everywhere (embedded unless `DATABASE_URL` is set), so
  development runs what ships.

Python stays where it is the better tool: the skills' analysis and page
scripts, and speech recognition (WhisperX, planned as a separate worker).

## What it does for the school

| School's problem | What the product does |
|---|---|
| Running Cambridge exams fairly on students' own phones | Exams from Pre A1 Starters to C2 Proficiency, every item type of the papers (choice, gaps, matching, key word transformation, writing, colouring, drawing). A server-authoritative timer that never pauses; extra minutes per student; a screen modelled on Cambridge's digital exam. Listening is a server state machine: tracks in order, play limits a reload cannot reset |
| Marking takes days | Deterministic grading on submit by the Cambridge key rules (accepted misspellings, word limits, numbers as digits or words, key word transformation halves). Claude finds right answers the key misses and credits them for every student at once |
| Parents and the school need a level, not a raw score | The approximate Cambridge English Scale score and CEFR level per skill, a printable report, CSV |
| Writing is slow to mark well | AI marks each text on Cambridge's own subscales for its level, with a reason per subscale; the code adds the marks up |
| Parents want to know how it went | A short report per student in Russian, ready to send by Telegram ([`student-report`](.claude/skills/student-report/SKILL.md)); a detailed review page for each honest student ([`student-review`](.claude/skills/student-review/SKILL.md)) |
| A test should check what *this* class learnt | Tests built per class by the [`class-test`](.claude/skills/class-test/SKILL.md) skill ([below](#tests-built-for-each-class)) |
| Lessons on exam practice | A lesson is an on-site mock exam: the teacher sees each student's part, progress and time live (WebSocket), plays Listening from one speaker, then the class checks part by part with names hidden |
| Vocabulary between lessons | Flashcards scheduled by FSRS; the grade comes from correctness *and* response time |
| AI or imported content must not reach students unchecked | Draft → preview → published for every exam and every AI text; the preview renders the same components the student sees, plus answers |
| Cheating on an unsupervised online exam | [Below](#catching-cheating) |

The interface is in English, Ukrainian and Russian (young learners need
their language for buttons); exam content stays in English.

### Tests built for each class

Small groups learn from different books at different paces, so a standard
practice test checks words the class never met. The
[`class-test`](.claude/skills/class-test/SKILL.md) skill builds a test per
class from the teacher's notes on it (level, coursebook units, words,
grammar, topics, typical mistakes): real Cambridge tasks for the long
reading and the writing, from books the class has not used; short
word-and-grammar parts written by Claude on the class's own words, in the
exact format of the real part, with keys drawn at random from a seed (a
balanced key is a pattern too). The teacher approves the test in the
preview before it is published.

B2 and C1 groups got outside practice papers instead of generated tasks:
these students may know Cambridge's free samples, and generated tasks at
B2–C1 first need a stricter eval on a golden set
([IDEAS.md](docs/IDEAS.md#feedback-from-students)).

## The harness: how Claude Code helps build and run the school

One developer cannot hand-write a school platform with exams, lessons, AI
marking and anti-cheating. Claude Code writes most of the code and does
most of the checking work, but it does not run the school: the teacher
does, and Claude Code helps. The harness is what makes that safe: every
session reads the same contract, every change passes the same gate, and
the agent's powers are set per tool.

> [!TIP]
> **A small harness, on stock Claude Code.** No agent framework and no
> orchestrator of our own: a 143-line `CLAUDE.md`, a 76-line
> `settings.json` of permissions, one 53-line hook, eight project skills of
> 50–350 lines of Markdown each, and the app's MCP server. Everything else is
> Claude Code as it ships: skills, subagents, worktrees, tool search,
> hooks. The work went into the rules and the gate, not the plumbing.

### What really helps Claude

| | Part | Why it helps |
|---|---|---|
| 1 | [CLAUDE.md](CLAUDE.md) and the docs ([DECISIONS](docs/DECISIONS.md), [DESIGN](docs/DESIGN.md), [PLAN](docs/PLAN.md)) | Every session starts from zero. Without them Claude would not know the stack, the decisions or where the work stopped, and would propose what was already rejected |
| 2 | A [format hook](.claude/hooks/post_edit.mjs) after every edit | The code is tidied at once: Claude spends no steps on formatting and never fails the gate on whitespace |
| 3 | Strict linters and types (clippy with every warning an error, TypeScript `strict`) | The most useful part: Claude gets an exact message of what is wrong and where, and fixes it itself. Without them the mistakes would surface only in the owner's hands |
| 4 | Tests on a real Postgres and end-to-end tests in a browser | Claude can check for itself that a feature works, not just that it compiles |
| 5 | One command, `mise run check` | Claude does not guess what to run: one command, one answer, done or not |
| 6 | One set of tool versions, pinned in [`mise.toml`](mise.toml) | Claude has exactly what CI has: no "passes for me, fails in CI" |
| 7 | MCP servers ([`.mcp.json`](.mcp.json)) | `school` gives direct access to tests and students; Playwright lets Claude open a screen and look at it; shadcn gives ready components instead of invented ones |
| 8 | Project [skills](.claude/skills/) | Step-by-step methods for the recurring jobs (reports, the cheating review, UI review), so nothing is explained twice |
| 9 | [agnix](https://github.com/agent-sh/agnix) in the gate | Checks that `CLAUDE.md`, the skills and the hooks are valid; otherwise Claude would quietly work without part of its instructions |
| 10 | Claude Code's memory | The owner's preferences survive `/clear` |

### Helps little: guards for the owner, not help for Claude

| | Part | What it is for |
|---|---|---|
| 11 | Git hooks and CI | Catch what Claude should have caught with `check` anyway: insurance |
| 12 | Secret scanning (betterleaks), OSV-Scanner, `cargo deny`, Renovate | Protect the project from leaks, vulnerabilities, wrong licences and stale dependencies; they do not make Claude faster |

### The rules Claude works by

| | Rule | What it means |
|---|---|---|
| 13 | Research before advice | Before recommending a stack, a library or a practice, Claude searches how it is done now and cites sources, never answers from memory |
| 14 | Check open source | Before adopting a library: its activity, contributors, downloads and licence. A weak one is built in-house |
| 15 | Science for learning | Timers, repetition and feedback are decided from papers, meta-analyses first, with the numbers, plus a separate honest verdict on whether they fit this school |
| 16 | Plan first | A task touching three files or more, or a hard one: a plan, the owner's "ok", then code |
| 17 | Nothing extra | Exactly what was asked; no "for the future", no abstraction before the third repetition |
| 18 | Never cheat the checks | No lint rule disabled; an exception carries its reason; generated files are never edited by hand; a new check is made to fail once before it is trusted |
| 19 | Errors | Find the real cause, never silence an error; stuck after two attempts, stop and explain |
| 20 | Domain rules | Content is published only after a person approved it; the timer depends on the mode (server-side in an exam, never on flashcards); every student answer is an event; every AI call logs its model, tokens and time |
| 21 | Privacy | Exams and student data live only in a private repository, never in this one or in a PR |
| 22 | Licences | Only permissive licences (MIT, Apache-2.0 and the like) in dependencies, because the exe is installed on the school's PCs |
| 23 | Git | Every change on its own branch with a **draft** PR; conventional commits (`feat(...)`, `fix(...)`); a green `check` before every commit; one PR per session, then `/clear` |
| 24 | Documentation | A README in every code folder, `CHANGELOG.md` after every change, comments in English |
| 25 | Code | Functions at most 50 lines, meaningful names, docs on every public item, no `unwrap` or `unsafe` in Rust |
| 26 | Working with agents | The main chat plans and decides with the owner; small tasks go to subagents |
| 27 | From memory (the owner's wishes) | Ideas go to [docs/IDEAS.md](docs/IDEAS.md); pasted data is saved as is, never "repaired"; a wish is not an order, only explicit decisions are applied; manual testing is the owner's, later |

> [!TIP]
> **Autonomy: the human makes decisions, not chores.** Seven steps of the
> MCP server (4b–10) were built by agents alone, in four parallel lanes of
> stacked draft PRs. Each agent read the handoff of the one before it,
> planned with the `plan` and `pre-mortem` skills, passed the gate, opened
> its PR and wrote the next handoff. Every question it would normally ask
> was decided the simplest way and logged with the options, the choice and
> the cost of overturning it. The owner read the log and merged.

**What Claude does alone and what needs the owner.**

| Claude Code, on its own | Only with the owner |
|---|---|
| Write code and tests on a branch, pass the gate, push, open a **draft** PR | Merge to `main`; product and scope decisions (recorded as "owner, date") |
| Mark Writing, find right answers missing from the key, screen and review every attempt, write feedback and reports | A verdict on a student; a new kind of answer for the key (a decided kind is credited without asking again) |
| Read the app and propose changes through MCP; flag an attempt | Approve a batch of changes (marks, time, feedback) once; undo is one call |
| Make exams and explanations as drafts | Publish anything to students |

## MCP server: the app as tools for Claude

Before it, Claude worked the app with `curl` and a token, SQL over `ssh`
and export scripts: several steps per question, quoting, room for a typo.
Now the app serves [30 tools](docs/MCP.md#tools) at `/mcp` on its own port
([`crates/server/src/mcp/`](crates/server/src/mcp/README.md), official Rust
SDK `rmcp`, protocol 2026-07-28).

- **Goal-shaped, not a copy of the HTTP API**: `pipeline_status` answers
  "what is left to do on this test, per student"; `integrity_flags`
  "who needs a closer look". Small tools chain; a combined tool is added
  only when the same chain comes back a third time.
- **Levels of trust.** Level 0 reads, allowed without asking. Level 1
  changes (marks, time, feedback, students, tests) go through one
  `apply_changes` batch the owner approves once, are journalled with the
  old value and undone with `undo_action`; `check_changes` runs the same
  code and rolls back first. Level 2 makes only drafts. Publishing,
  deleting, passwords, network and AI settings have no tool at all.
- **Safe by construction**: loopback only, even when the app is open to the
  classroom network; a worker token only a process on the PC can read; a
  browser's `Origin` refused; a server elsewhere is reached through an
  ssh tunnel. A student's text comes fenced with a random id per answer,
  as data, never instructions.
- **Every answer links** to the teacher's page for that test and student.

> [!TIP]
> **MCP design: "MCP gives the hands, a skill gives the method."** The
> tools compute; the skills hold the judgement. The thresholds of 21
> cheating signs live in Rust with a named constant and a reason each, and
> every report of the old Python review script was ported with its numbers
> checked against the script on the same attempts.

## The checking pipeline: skills over MCP

After a student hands in, the work goes through a fixed order, set by the
owner so that the feedback reflects the final marks:

```text
Writing marked ─▶ answers missing from the key ─▶ cheating review ─▶ feedback ─▶ report / review page
  ai-worker        key_mismatches,                 integrity-review    ai-worker    student-report,
                   propose_key_answer                                               student-review
```

`pipeline_status` tells Claude the next step for each student. The AI jobs
queue in Postgres, so nothing is lost or paid twice; Claude Code itself is
the first AI provider and takes jobs through MCP
([`ai-worker`](.claude/skills/ai-worker/SKILL.md)).

> [!TIP]
> **The human is taken out of the loop, except for decisions.** On the
> winter exam there was no "teacher checks the marks" step. Claude marked,
> searched the key gaps, screened every attempt and inspected the flagged
> ones, then asked the owner **once per batch**: every open question
> (a new kind of answer, every sign of cheating found, even a weak one) in
> one message. After the answers it applied the marks, wrote the feedback
> and gave the reports. A student with an open question got no report yet.

## Catching cheating

An exam taken at home on a phone invites help: a translator in another tab,
a chatbot, a classmate's answers, a parent beside the student. Three
layers:

1. **The runner records behaviour**, append-only and apart from grading:
   leaving and coming back (to the millisecond, by the page's monotonic
   clock), pastes (from outside: refused), text that arrived without
   typing, every save of every answer (so a Writing text can be
   **replayed**), moves between parts, paragraphs on screen, the device,
   a browser translating the page. The students are not told what is
   recorded. Details:
   [`crates/server/src/integrity/`](crates/server/src/integrity/README.md).
2. **21 deterministic signs** (`integrity_flags`), against the peers on the
   same questions, in two tiers: `suspicion` (look closer) and `annul` (a
   strong sign, annulled once false alarms are ruled out). A flag never
   changes a mark by itself.
3. **The [`integrity-review`](.claude/skills/integrity-review/SKILL.md)
   skill** inspects only the flagged students, part by part
   (`behaviour_timeline`: leaves, returns, pace, Writing replay, Listening
   answers against the recording, devices), and gives evidence with a
   confidence level, never "100%".

> [!TIP]
> **Data analysis.** The signs are measurable, not hunches: a long text
> "read" faster than a native reader (238 words a minute, Brysbaert 2019)
> with 80 % right; right answers sooner than reading the question allows,
> with the chance of guessing so well under 1 in 1000; Listening answers
> typed before the speaker says them; three or more identical *rare* wrong
> answers shared with another student, never a popular distractor. A sign
> counts only when it differs from the peers and from the student's own
> pace elsewhere.

What the winter exam caught (patterns, no names; the most inventive cases are told in [CHEATING-CASES.md](docs/CHEATING-CASES.md)):

| Pattern | Level where it was found |
|---|---|
| A ready text refused at paste, then retyped by hand in an even copying rhythm | A2, B1, B2 |
| Whole phrases from the phone keyboard's suggestions or dictation | A2, B2 |
| Listening answered with the recording never played, or before the clue was heard | A2, B1, B2 |
| Listening answers turned into the key's words minutes after the recording ended | A2, B2 |
| Two students of one group answering together, the same rare wrong answers | A2, B2 |
| Long texts opened, a two-minute leave, then wrong answers fixed seconds after short leaves | C1 |
| A long text "read" three times faster than a native reader, all right | B1 |
| Sentences far above the student's level after silent pauses | A2 |

**B2 and C1 cheated more cleverly**, so the review there went part by part:
keyboard suggestions instead of pastes, answers shared live between two
students, a key looked up after the recording, leaves timed to the
opening of a long text. At B2 First, 12 students had at least one part
annulled; at C1 one, and another C1 student's flag was kept as a
suspicion without annulling.

**Deliberately not treated as cheating:** a picture-story character read as
two people; a few seconds away (a phone's notification shade); fast
typing (swipe keyboards); a broken connection that batched events (time is
rebuilt from the page's clock); a short keyboard suggestion. When in doubt,
no flag. The owner talks to the student and decides.

## How the skills were made: from real cases to rules to code

The skills were not written up front. Each started as the owner doing the
job by hand with Claude, and grew from real cases:

1. **Do it together.** On the first exam days Claude exported the
   attempts over ssh and read them with a Python script; the owner judged.
2. **Record every verdict.** Each review became a case: what Claude
   reported, the owner's verdict and the owner's own words, verbatim
   (47 cases, in the private content repository, since they name students).
3. **Patterns become rules.** When the same reasoning came back, it became
   a numbered rule linked to its cases (40 rules: "one part cheated, only
   that part annulled", "a refused paste is a suspicion; the text the
   student typed after it decides"). The skill reads them before every
   review, and a past case like the new one is cited as a precedent.
4. **Rules become code.** Stable rules moved into the app as signs with
   named thresholds (`integrity_flags`), so the skill no longer reads raw
   logs to find them.
5. **A few self-sufficient skills.** The result is short skills that need
   no reminders: the order of the pipeline, what to ask, what never to
   hold against a child.

> [!TIP]
> **Knowledge elicitation, not prompt guessing.** The owner's judgement
> was turned into written rules and then into tested code, case by case.
> A rule is amended when a real case contradicts it (keyboard input,
> Listening answers changed late, reading speed were all amended during
> the exam), and every amendment names the case that caused it.

## Token economy

> [!TIP]
> **LLM cost engineering. 34× fewer tokens, measured.** On the winter
> exam's twelve group tests, the raw behaviour logs (every event and every
> save of every answer) came to 6.2 MB, about 1.7 million tokens: more than
> Claude can read. The screen the app computes from them (`integrity_flags`,
> every sign with its numbers and one line of evidence) came to 179 KB,
> about 50,000 tokens: **34× less** over the whole exam, 13–73× per test.
> The longer the exam, the bigger the saving: **56–73×** on the B2 First
> and C1 Advanced tests, whose logs are the largest.

| Optimisation | Effect |
|---|---|
| The server computes, Claude reads the result | Numbers and one line of evidence per sign instead of event logs (above) |
| Screen first, then look closer | The close review reads one part and one span of time where a sign points, not the whole attempt. Today the screen trips a sign on most attempts, so it narrows *where* to look more than *whom*; calibrating it on the exam's verdicts is next |
| Compact answers with limits | At most 300 lines per report, 40 characters per answer, a text's context around a pause instead of the whole text; Claude Code's limit is 25,000 tokens per answer |
| Tool schemas loaded on demand | The 30 tools' schemas are 174 KB, some 50,000 tokens; Claude Code's tool search reads a schema only when the tool is needed |
| Claude Code as the AI provider | Jobs taken from a queue by the subscription's agent, no API key in the app; a job is never paid twice |
| One PR per session, state in the repo | Each session starts clean from `CLAUDE.md`, `PLAN.md` and a handoff, not a long chat |
| Subagents for small tasks | A search, a gate run or a PR body happens outside the main context |
| Docs-only gate | A Markdown-only change runs spelling, lint and secrets checks, not the Rust build |

## Finding weak spots and what to study

| Where the data shows it | What the product does |
|---|---|
| Which skill | Marks by skill per student, side by side for the whole test; the Cambridge scale per skill |
| Which question and why | [`mistake-analysis`](.claude/skills/mistake-analysis/SKILL.md) groups wrong answers by cause (a grammar point, a word, a trap of the part) and leaves explanations as drafts |
| The student's own review | [`student-review`](.claude/skills/student-review/SKILL.md): each mistake's cause, the trap behind it and a one-line lifehack, the marks on the Cambridge scale; a page only for students with nothing annulled: the page is a reward |
| Writing | Marks on each Cambridge subscale with the AI's reason, so "weak Organisation" is not mixed up with "weak Language" |
| Feedback by skill | Questions named by their place, a weakness only when three or more questions show it, about the tasks, never the person |
| Slow vs wrong | Every answer is an event (who, which item, correct or not, response time, mode) |
| Vocabulary | Flashcards: wrong → Again; correct but slower than 2 × the student's median → Hard, so the word comes back sooner; fast twice on different days → Easy ([DECISIONS.md](docs/DECISIONS.md#flashcard-grades-from-correctness-and-response-time), with the papers behind it) |

**Planned** ([IDEAS.md](docs/IDEAS.md#understanding-each-student)): a level
per student and per skill, a "pace reader" that finds where a student slows
down in a task, and lesson mistakes turned into flashcards.

## Engineering highlights

- **Quality gate** ([`mise.toml`](mise.toml), the approach of
  [dev-quality-gates](https://github.com/mokevnin/dev-quality-gates)):
  rustfmt; clippy pedantic with warnings as errors, no `unwrap`/`expect`
  outside tests, `unsafe` forbidden, docs on every public item, functions
  at most 50 lines; tests against a real Postgres per test; sqlx offline
  data matches the queries; cargo-deny (permissive licences only, since the
  exe ships to the school's PCs) and cargo-machete; oxlint, oxfmt, tsc,
  knip; the generated API client matches the server; i18n catalogs
  complete; Playwright end-to-end with axe on every main page at 375 and
  1440 px; betterleaks, OSV-Scanner, typos, rumdl, agnix for the agent
  config. A new check is proven to fail once before it is trusted. CI also
  builds the exe on Windows, starts it on empty data, crashes it and
  restores its own backup.
- **AI layer** ([`crates/server/src/ai/`](crates/server/src/ai/README.md)):
  every AI task is a job in Postgres; the teacher orders the providers and
  a job falls through to the next on failure. Every call is logged with
  provider, model id, tokens where reported, and latency; model names come
  from configuration.
- **Correctness by construction**: grading is a pure function, the
  attempt's time is a ledger tested for reloads and extra minutes, the
  integrity tables refuse `UPDATE` and `DELETE`, an attempt is graded once
  even when two runs race.
- **Backups**: hourly dumps while the data changes and before every
  migration, retention of 24 hours, 14 days and 12 months, a `restore`
  that checks the dump and restores into a database of its own before
  swapping it in.
- **Build speed** is measured after every step against a target of about
  10 s for edit + build; recent steps are over it, and the record says so
  ([docs/compile-times.md](docs/compile-times.md)).
- **UI** follows a written design system ([docs/DESIGN.md](docs/DESIGN.md)):
  a dense teacher theme and a phone-first student theme from one token set
  (shadcn/ui on Base UI, Tailwind v4), WCAG AAA body contrast for students.

## Status and roadmap

From [docs/PLAN.md](docs/PLAN.md#status):

| Stage | State |
|---|---|
| UI foundation, exam bank, content editor with versions | Done |
| Exams: accounts and groups, runner, grading, results, report | Done |
| Integrity: telemetry, rules, behaviour logs, the review skill learning from verdicts | Done |
| AI: providers and jobs, Writing marking, feedback by skill, explanations | Done |
| MCP server: 30 tools, every report of the review script in the app | Done (steps 1–13) |
| Lesson as a mock exam (each student alone) | Done |
| Backups | Dumps and restore done; a status page and a second copy folder next |
| Next | "Together" lessons (answering in turn, a teacher screen and a class screen); IQ tests; all Cambridge levels imported |

Ideas and their status: [docs/IDEAS.md](docs/IDEAS.md). History:
[CHANGELOG.md](CHANGELOG.md).

## Layout

| Path | What it is |
|---|---|
| `crates/server/` | HTTP and MCP server (Rust, Axum, rmcp) and database access (sqlx, Postgres) |
| `crates/dev-db/` | Dev tool: runs a command against a throwaway migrated Postgres |
| `web/` | Web app (React, TypeScript, Vite) |
| `.claude/skills/` | Project skills for Claude Code |
| `.claude/mcp/` | How Claude Code connects to the app's MCP server |
| `docs/` | Plan, decisions, MCP spec, ideas, design system |

## Run it

Needs [mise](https://mise.jdx.dev). On Windows also the Visual Studio Build
Tools with the C++ workload (the Rust linker).

```bash
mise install          # Rust, Node, pnpm and every checker, pinned
mise run setup        # frontend dependencies
hk install --mise     # git hooks
mise run check        # the quality gate (the docs gate if only Markdown changed)
cargo run -p server   # http://127.0.0.1:8080/health (starts an embedded Postgres)
cd web && pnpm dev    # http://localhost:5173
```

The one exe for a teacher's Windows PC (Postgres and the web app inside,
data in `%LOCALAPPDATA%\EnglishSchool`, opens the browser):

```bash
mise run exe              # dist/english-school.exe
mise run exe-smoke-test   # start it on empty data, crash it, restore its backup, start again
english-school.exe backups              # the dumps, oldest first
english-school.exe restore <file.dump>  # checks the dump, keeps the replaced database
```

How backups are kept and restored, by hand too:
[`crates/server/src/backup/README.md`](crates/server/src/backup/README.md).

## Licence

The source is public to read, but no licence is granted: all rights reserved.
See [docs/DECISIONS.md](docs/DECISIONS.md#product).
