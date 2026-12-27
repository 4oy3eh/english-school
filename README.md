# English School

A platform for one real language school: Cambridge-format exams, live
lessons run as mock exams, flashcards with spaced repetition and per-student
results. It is also a research project on bringing AI into a school's daily
work, and a portfolio; it is not for sale. The school's winter exam of
December 2026 (twelve group tests, from young learners to C1) ran on it, on
a rented 2 vCPU server load-tested for 100 students at once, for about $2.

This is the second iteration. The first, in Python, is public as
[english-exam-platform](https://github.com/4oy3eh/english-exam-platform).

| At a glance | |
|---|---|
| Users | One school: a teacher at a desktop, students from about 7 years old on phones |
| Stack | Rust (Axum, Tokio, sqlx), PostgreSQL, React + TypeScript (strict), Vite |
| Runs as | One Windows exe on the teacher's PC with Postgres inside; the same build on a cloud server for the exam |
| AI | Writing marking, feedback by skill, explanations, integrity review, tests per class; the teacher can change every AI mark, and AI-written text reaches students or parents only after approval |
| Built by | One developer directing Claude Code under written rules and a strict quality gate ([how](#how-it-is-built-ai-assisted-development-as-a-business-decision)) |

Contents: [Iteration 1 and the rewrite](#iteration-1-python-and-why-it-was-rewritten) ·
[What it does for the school](#what-it-does-for-the-school) ·
[Catching cheating](#catching-cheating) ·
[Finding weak spots](#finding-weak-spots-and-what-to-study) ·
[How it is built](#how-it-is-built-ai-assisted-development-as-a-business-decision) ·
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

- **The compiler checks the AI's work.** Most code is written by Claude
  Code; Rust's type system, sqlx's compile-time SQL checks against the
  schema (`.sqlx/` offline data) and TypeScript `strict` with
  `noUncheckedIndexedAccess` catch its mistakes before a test runs. Java/Spring
  was rejected for runtime "magic" the compiler does not catch.
- **One API contract end to end.** The server's OpenAPI document (utoipa)
  generates the web client (orval, TanStack Query); the gate fails when they
  drift.
- **One file for the teacher.** A Windows exe with Postgres and the web
  app inside: double-click, the browser opens; no Docker, no Python install,
  no tunnel. Postgres everywhere (embedded unless `DATABASE_URL` is set), so
  development runs what ships.
- **And it turned out light:** one server process with Postgres beside it
  passed a load test of 100 students on a 2 vCPU droplet before the exam.

Where Python was fine: most problems in the table above are design
problems, not the language's, and iteration 1's grading rules and integrity
thresholds were ported from it. Python stays where it is the better tool:
the analysis scripts of the Claude Code skills, and speech recognition
(WhisperX, planned as a separate worker).

## What it does for the school

| School's problem | What the product does |
|---|---|
| Running Cambridge exams fairly on students' own phones | Exams from Pre A1 Starters to C2 Proficiency, every item type of the papers (choice, gaps, matching, key word transformation, writing, colouring, drawing). A server-authoritative timer that never pauses; extra minutes per student; a screen modelled on Cambridge's digital exam (one part per screen, navigator, review ticks, highlighting, word counter). Listening is a server state machine: tracks in order, play limits a reload cannot reset, a failed track resumed or skipped |
| Marking takes days | Deterministic grading on submit by the Cambridge key rules (accepted misspellings, word limits, numbers as digits or words, key word transformation halves); a sweep grades attempts whose time ran out. The teacher overrides any mark and can add an answer to the key for every student at once |
| Parents and the school need a level, not a raw score | The approximate Cambridge English Scale score and CEFR level per skill (A2 Key to C2, by Cambridge's tables), a printable report, CSV |
| Writing is slow to mark well | AI marks each text on Cambridge's own subscales for its level (Content, Communicative Achievement, Organisation, Language), with a reason per subscale; the code adds the marks up and the teacher can change any subscale |
| A test should check what *this* class learnt | Tests built per class by the [`class-test`](.claude/skills/class-test/SKILL.md) skill ([below](#tests-built-for-each-class)) |
| Lessons on exam practice | A lesson is an on-site mock exam: everyone starts together, the teacher sees each student's part, progress and time live (WebSocket), switches between teacher-paced and student-paced, plays Listening from one speaker, can stop the exam, then the class checks part by part with names hidden until the teacher shows them |
| Vocabulary between lessons | Flashcards scheduled by FSRS; the grade comes from correctness *and* response time ([below](#finding-weak-spots-and-what-to-study)) |
| AI or imported content must not reach students unchecked | Draft → preview → published for every exam and every AI text; the preview renders the same components the student sees, plus answers |
| Cheating on an unsupervised online exam | [Below](#catching-cheating) |

The interface is in English, Ukrainian and Russian (young learners need
their language for buttons); exam content stays in English.

### Tests built for each class

Small groups learn from different books at different paces, so a standard
practice test checks words the class never met. The
[`class-test`](.claude/skills/class-test/SKILL.md) skill builds a test per
class from the teacher's notes on it (level, coursebook units, words,
grammar, topics, typical mistakes):

- **The long reading texts and the writing tasks are real Cambridge tasks**
  at the class's level, from books the class has not used.
- **The short word-and-grammar parts are written by Claude on the class's
  own words**, in the exact format of the real part (for A2 Key: Part 1
  notices drawn as pictures, Parts 4 and 5 cloze). Multiple-choice keys are
  drawn at random from a seed, never evened out by hand (a balanced key is a
  pattern too).
- The exam is checked by importing it into a throwaway database, every
  task's source and key is documented, and **the teacher approves the test
  in the preview before it is published** ([DECISIONS.md, "Mixed
  tests"](docs/DECISIONS.md#mixed-tests-2026-12-24)). Nothing goes out
  automatically.

The winter exam's group tests were built this way, except the C1 group's
and part of one other, which used outside practice papers because the
students may know Cambridge's free samples. **Planned:** generated tasks for
advanced levels (B2–C1) and generation inside the app, which first need a
stricter eval on a golden set
([IDEAS.md](docs/IDEAS.md#feedback-from-students)).

## Catching cheating

An exam taken at home on a phone invites help: a translator in another tab,
a chatbot, a classmate's answers, a parent beside the student. The approach
has three layers:

1. **The runner records behaviour**, append-only and apart from grading.
2. **Deterministic rules in the app** turn it into flags with the attempt's
   own numbers. A flag never changes a score (a test checks that grading
   never reads the integrity module).
3. **The [`integrity-review`](.claude/skills/integrity-review/SKILL.md)
   skill** (Claude Code, outside the app, no LLM key in the app) rebuilds
   each timeline and weighs it against the peers. It gives evidence with a
   confidence level; **the teacher decides**.

### What the runner records

| Signal | How |
|---|---|
| Leaving and coming back | The page hidden (another tab or app) and the window losing focus while visible (a translator beside the test), each with the page's monotonic clock, exact to the millisecond |
| Pastes | Text copied inside the test pastes, as in Cambridge's digital exam; a paste or drop from outside is **refused**, and only its length is kept, never the text |
| Text without typing | One input of 12+ characters, or any made by a script or an extension |
| Answer timing | Every change of an answer; every save kept as a splice, deleted text included, so a Writing text can be **replayed** save by save |
| Device | A browser id kept in its storage (not the IP: phones switch networks), its screen and pixel ratio, and the device model where the browser tells it |
| Where the student was | Every move between parts, every question opened, and which paragraphs of a long text stayed on screen after scrolling stopped |

Budgets keep a buggy page from flooding the table, a retried batch is kept
once, and the students are not told what is recorded (the note on a refused
paste says only what may be pasted). Details:
[`crates/server/src/integrity/`](crates/server/src/integrity/README.md).

### Flags in the app

The teacher sees the strongest flag in the results table and, on a
student's work page, every flag with its numbers and links to the raw
events: systematic answers within 2 s of coming back, long time away (time
in another window shown apart), a second browser during the attempt, a
large refused paste, text that appeared without typing. Thresholds come
from iteration 1, minus the rules that gave false flags there. When in
doubt, no flag: a leave whose return was never seen is dropped.

### The integrity-review skill

When the teacher suspects someone, Claude Code exports the attempts of the
same test read-only and runs reports on them: each leave and the minute
after it, pace and marks per part against the peers, a replay of every
Writing save with pauses placed in the text, Listening answers against the
recording's timeline, where the student was in any pause, every browser
across attempts. A sign counts only when it differs from the peers and
from the student's own pace elsewhere. The report gives each sign with its
numbers, a confidence level (strong, moderate, weak, none; never "100%" or
"proven"), and an oral check that would settle it (explain words from your
own text, retell the text you answered fastest).

Illustrative patterns, written generically (no real case):

| Pattern | Read as |
|---|---|
| The page is hidden for a minute or more; within seconds of the return a refused paste about the length of the answer lands in the open Writing item; then the same text is typed in long even runs with no pause to think | Strong: copying by hand what the paste refused |
| A Writing text grows in large single inserts, is never reworded, and almost nothing is deleted, while peers stop, delete and rephrase | Medium: retyping from another screen |
| Minutes without any event, then a part's answers a few seconds apart, all right, including those most peers got wrong | Medium: a photo of the screen sent to an AI looks like this and leaves no event |
| The first answer of a reading part comes sooner than reading its text could take, or right answers about the end of a long text the student never scrolled to | Medium: the answers came from elsewhere |
| A second browser id joins mid-attempt, or two students' attempts come from one browser | Strong / a question for the teacher: a second device, or a shared one |
| Answers given while the speaker says them, changed in the second play, falling for the same distractors as peers | Honest work |

**Deliberately not treated as cheating:** a picture-story character read as
two people (a reading of black-and-white pictures, not a fault of content;
the Writing mark is not lowered); a run of answers written one box off,
which looks like notes copied in, not help; a phone attempt with no leave
at all, which is read as at most a hint from someone beside the student; a few
seconds away (a phone's notification shade stays under every threshold);
fast typing (swipe keyboards). Signals that cannot be confirmed in a
browser (screenshots, an "overlay" blur) and a single "suspicion %" number
were not ported. The tool gives evidence; the teacher talks to the student
and decides.

In review: the skill keeps the teacher's past verdicts and reasoning (in
the private content repository, since they name students) and reads them
before every review, and two new reports (answers known before a return,
reading pace far from the peers').

## Finding weak spots and what to study

| Where the data shows it | What the product does today |
|---|---|
| Which skill | Marks by skill per student, side by side for the whole test; the Cambridge scale per skill |
| Which part and question | The work page shows each answer beside the key; in a lesson's check the teacher sees how many got each question right |
| Writing | Marks on each Cambridge subscale with the AI's reason, so "weak Organisation" is not mixed up with "weak Language" |
| Why, in words | **Feedback by skill** written by AI from the marks and answers: questions named by their place, a strength or weakness only when three or more questions show it, "no weakness" said plainly rather than invented, about the tasks, never the person. The teacher approves it before the printed report shows it; a changed mark makes it stale |
| Slow vs wrong | Every answer is an event (who, which item, correct or not, response time, mode); exam answers time from the part's first showing |
| Vocabulary | Flashcards: wrong → Again; correct but slower than 2 × the student's median → Hard, so the word comes back sooner; fast twice on different days → Easy. FSRS schedules from that grade ([DECISIONS.md](docs/DECISIONS.md#flashcard-grades-from-correctness-and-response-time), with the papers behind it) |

The integrity skill's `parts` report also puts a student's pace and
accuracy on each part beside the peers' on the same test.
**Planned, not built** ([IDEAS.md](docs/IDEAS.md#understanding-each-student)):
a level per student and per skill, a "pace reader" that finds where a
student slows down or loops in a task, explanations at those points,
lesson mistakes turned into flashcards, and a report of which words and
grammar rules trouble each student.

## How it is built: AI-assisted development as a business decision

One developer cannot hand-write and maintain a school platform with exams,
lessons, AI marking and anti-cheating. Claude Code writes most of the code;
the safety comes from rails that make every change checkable, and from
keeping decisions, merges and students with people.

**The spec.** [docs/PLAN.md](docs/PLAN.md) splits the work into steps, each
approved by the owner, each with a "Done when" stated as tests (and the
test names once built). [docs/DECISIONS.md](docs/DECISIONS.md) records every
decision with its reason, its date and its sources. [CLAUDE.md](CLAUDE.md)
is the contract every session reads: stack, commands, the four domain rules,
code style, privacy. Its research rules: before recommending a tool,
search how it is done now and cite sources; before adopting open source,
check activity, contributor spread, downloads and licence (weak ones are
built in-house); for learning-effect questions read papers, meta-analyses
first, and judge separately whether they transfer to this school.

**The gate.** `mise run check` (the approach of
[dev-quality-gates](https://github.com/mokevnin/dev-quality-gates)) runs the
same checks locally, in the `hk` git hooks and in CI; tool versions are
pinned in [`mise.toml`](mise.toml). A change that touches only Markdown
runs a light docs gate (spelling, Markdown lint, secrets, file size, agent
config) instead of the full one. A new check is proven to fail once
before it is trusted. Lint rules are never disabled to get green; every
exception carries its reason.

**What Claude does alone and what needs the owner.**

| Claude Code, on its own | Only with the owner |
|---|---|
| Write code and tests on a branch, run the gate, commit, push, open a **draft** PR | Approve a plan before work starts; product and scope decisions (recorded as "owner, date") |
| Research libraries and papers, draft decisions with sources | Merge: `main` is protected, every change goes through a PR whose `check` job passes, admins included |
| Split work across subagents, one PR per session; state lives in the repo, not the chat | Anything on the live exam server, any verdict on a student, annulling marks |
| Run project skills (`ai-worker`, `class-test`, `integrity-review`, `ui-review`, `research`) | Publishing content to students (draft → preview → published) and pushing the private content repository |

A post-edit hook formats each file Claude writes. Exams, student history
and integrity cases live in a private repository Claude can read but never
copies here.

## Engineering highlights

- **Quality gate** ([`mise.toml`](mise.toml)): rustfmt; clippy pedantic with
  warnings as errors, no `unwrap`/`expect` outside tests, `unsafe`
  forbidden, docs on every public item, functions at most 50 lines; tests
  against a real Postgres per test; sqlx offline data matches the queries;
  cargo-deny (permissive licences only, since the exe ships to the school's
  PCs) and cargo-machete; oxlint, oxfmt, tsc, knip; the generated API client
  matches the server; i18n catalogs complete; Playwright end-to-end with axe
  and Impeccable's detector on every main page at 375 and 1440 px;
  betterleaks, OSV-Scanner, typos, rumdl, jactionlint, agnix for the agent
  config. CI also builds the exe on Windows, starts it on empty data, crashes
  it and restores its own backup.
- **AI layer** ([`crates/server/src/ai/`](crates/server/src/ai/README.md)):
  every AI task is a job in Postgres, so nothing is lost or paid twice. The
  teacher orders the providers; a job falls through to the next on failure.
  The first provider is Claude Code itself (the
  [`ai-worker`](.claude/skills/ai-worker/SKILL.md) skill takes jobs through
  the app's MCP server); the OpenAI, Claude and Gemini API providers are stubs until a
  task needs them. Every call is logged with provider, model id, tokens
  where the provider reports them, and latency; model names come from
  configuration. Student text is fenced as data in prompts.
- **Correctness by construction**: grading is a pure function, the
  attempt's time is a ledger tested for reloads and extra minutes, the
  integrity tables refuse `UPDATE` and `DELETE`, an attempt is graded once
  even when two runs race.
- **Backups**: hourly dumps while the data changes and before every
  migration, retention of 24 hours, 14 days and 12 months, a `restore`
  command that checks the dump and restores into a database of its own
  before swapping it in, and a test that restores into an empty data folder.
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
| Integrity: telemetry, rules, behaviour logs, review skill | Done; the skill learning from verdicts in review |
| AI: providers and jobs, Writing marking, feedback by skill, explanations (first experiment) | Done |
| Lesson as a mock exam (each student alone) | Done |
| Backups | Dumps and restore done; a status page and a second copy folder next |
| Next | An MCP server so Claude drives the app through tools; "together" lessons (answering in turn, a teacher screen and a class screen); IQ tests; all Cambridge levels imported |

Ideas and their status: [docs/IDEAS.md](docs/IDEAS.md). History:
[CHANGELOG.md](CHANGELOG.md).

## Layout

| Path | What it is |
|---|---|
| `crates/server/` | HTTP server (Rust, Axum) and database access (sqlx, Postgres) |
| `crates/dev-db/` | Dev tool: runs a command against a throwaway migrated Postgres |
| `web/` | Web app (React, TypeScript, Vite) |
| `.claude/skills/` | Project skills for Claude Code |
| `docs/` | Plan, decisions, ideas, design system |

## Run it

Needs [mise](https://mise.jdx.dev). On Windows also the Visual Studio Build
Tools with the C++ workload (the Rust linker).

```bash
mise install          # Rust, Node, pnpm and every checker, pinned
mise run setup        # frontend dependencies
hk install --mise     # git hooks
mise run check        # the quality gate (the docs gate if only Markdown changed)
```

Run it:

```bash
cargo run -p server   # http://127.0.0.1:8080/health (starts an embedded Postgres)
cd web && pnpm dev    # http://localhost:5173
```

The one exe for a teacher's Windows PC (Postgres and the web app inside,
data in `%LOCALAPPDATA%\EnglishSchool`, opens the browser):

```bash
mise run exe              # dist/english-school.exe
mise run exe-smoke-test   # start it on empty data, crash it, restore its backup, start again
```

### Backups and restore

The app dumps its database every hour while the data changes, and before
every migration, into `backups` in its data folder
(`%LOCALAPPDATA%\EnglishSchool\backups` for the exe, never a OneDrive
folder). It keeps the newest dump of each of the last 24 hours, 14 days
and 12 months (hours, days and months without a dump do not count), the last
5 dumps before a migration and the last 3 before a restore. Each dump
`english_school-<UTC time>-<kind>.dump` has an info file `.json` with its
checksum and the rows of every table.

To go back to a dump, close the app, then:

```bash
english-school.exe backups                   # the dumps, oldest first
english-school.exe restore <file.dump>       # cargo run -p server -- restore <file.dump>
```

`restore` checks the dump (its checksum when it has an info file; a dump
from another server, such as the exam server's `pg_dump -Fc`, has none),
refuses one made by a newer app, dumps the current database first, restores
into a database of its own and checks it, and only then puts it in place;
the replaced database is kept as `english_school_replaced_<time>`. The next
start applies the migrations the dump does not have. A manual emergency
restore is in `crates/server/src/backup/README.md`.

## Licence

The source is public to read, but no licence is granted: all rights reserved.
See [docs/DECISIONS.md](docs/DECISIONS.md#product).
