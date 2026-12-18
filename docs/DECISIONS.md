# Decisions and roadmap

Decisions taken while planning the rewrite (December 2026), with the reasons
and the sources they rest on. Newest decisions win; a reversed decision is
edited here, not left standing.

## Product

- Start with one school; design so the platform can be sold to other schools
  later. Data-protection work (GDPR, processor agreements) comes later.
- First it must run on a teacher's PC to hold a test or a lesson; later on an
  always-on server. Same binary and the same database engine in both cases.
- The previous Python version (`../EnglishSchoolLiza`) stays as it is; its
  test data may be wiped.

## Roadmap (not built yet)

- **Live lessons.** The teacher picks a task (for example a listening for
  B2/C1/C2) and opens an interactive session in two modes: teacher-only control,
  or everyone can play/pause, pick an option and check. Explanations are
  generated once by AI and approved by the teacher.
- **"Make a similar task"**: generate a new task of the same type and level.
- **Hotkey in the web UI** to flag a bug, a text problem or something unclear.
- **Student accounts**, online homework, statistics.
- **Own flashcards** (instead of paying for Quizlet): per-student spaced
  repetition, decks generated automatically from the student's weak words.
- **Weakness analysis** across homework and lessons: which skills and which
  words cause trouble; feeds the flashcards.
- **Content preview engine** for approving drafts (tested separately by the
  owner).

## Stack

| Area | Choice | Why |
|---|---|---|
| Backend | Rust, Axum | Compiler feedback suits AI-written code; Axum is the default Rust web framework (210M downloads/90 days). |
| Database | PostgreSQL + sqlx | SQL checked against the schema at compile time. |
| Frontend | React + TypeScript, Vite, TanStack Router/Query | Common 2026 default for an SPA. |
| API types | utoipa → OpenAPI → orval (TanStack Query hooks) | Codegen from widely used tools instead of a young framework. |
| Spaced repetition | `fsrs` crate (FSRS, used by Anki) | Quality checked: Anki uses it, active, BSD. |
| Background jobs | apalis (Postgres) | Stable 1.x, frequent releases. |
| Auth | in-app (axum-login) first, school SSO via OIDC later | An external identity server is too heavy for a teacher's PC. |
| Speech recognition | Python worker (WhisperX) | No Rust equivalent; stays a separate process. |

Rejected: Java/Spring Boot (more runtime "magic" the compiler does not catch;
the user prefers Rust), Loco (small: about 210k downloads/90 days, minor
releases broke the API, SeaORM checks the schema only at runtime), PostgREST /
Supabase as the main backend (the value is in server logic), Quizlet clones
Quenti and Scholarsome (stale, AGPL), H5P (its own content format).

## Domain rules

- The old rule "correct answers never reach the client" is dropped.
- Content goes draft → preview → published after a human approves it.
- Timer by mode: exam and mock exam yes; discussion lesson no; flashcards never.
- Every answer is an event with its response time; response time affects
  scheduling.

## Evidence behind the flashcard timer decision

- Chan et al. 2024 (J. Exp. Psychology: General, 6 experiments): a response
  deadline lowers accuracy during practice but does not change the testing
  benefit. <https://par.nsf.gov/servlets/purl/10511813>
- Jazbutis et al. 2023 (randomised, n = 211 adults): timed and untimed practice
  forgot equally; untimed transferred better; timing raised stress.
  <https://jnc.psychopen.eu/index.php/jnc/article/view/7721>
- Elgort 2011: response time and its variability show how automatic a word is,
  hence response time feeds scheduling.
  <https://www.lextutor.ca/freq/lists_download/elgort_2011.pdf>
- Fuchs et al. 2013: speeded practice helped young children automate facts
  they already knew; it is not about learning new items.
  <https://pmc.ncbi.nlm.nih.gov/articles/PMC3779611>
- No study found that tests foreign-language flashcards with and without a
  timer on long-term retention; our own response-time data can test it later.
