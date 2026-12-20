# web

The web app (React, TypeScript, Vite), with TanStack Router for pages,
TanStack Query for server data, and shadcn/ui on Base UI with Tailwind v4
for the look (`docs/DESIGN.md`).

| Item               | Where                            | What it does                                                                                                                                                                                                                                                |
| ------------------ | -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| entry              | `src/main.tsx`                   | Loads the Geist font and the tokens, and mounts the router inside the query client into `#root` of `index.html`.                                                                                                                                            |
| `router`           | `src/router.tsx`                 | The routes, defined in code, with the role guards in `beforeLoad` (map: `docs/DESIGN.md`, "Navigation"). `/login` bare; `/`, `/teacher/…`, `/cards` and `/lessons` in the shell; `/lessons/$lessonId` in the focus frame; anything else the not-found page. |
| shell              | `src/shell/`                     | The frames pages sit in: the shell with the role's sections (sidebar, bottom bar on a phone), the bare frame, the focus frame of a lesson, the not-found page, the guards; see `src/shell/README.md`.                                                       |
| `LoginPage`        | `src/pages/LoginPage.tsx`        | Username and password form; goes to `/` after login, which leads to the role's first section.                                                                                                                                                               |
| `StudyPage`        | `src/pages/StudyPage.tsx`        | `/cards`, student: pick a topic or all, type the answer to each due card. No timer is shown; the time to the first correct letter and to sending are measured silently.                                                                                     |
| `TeacherCardsPage` | `src/pages/TeacherCardsPage.tsx` | `/teacher/cards`, teacher: create a deck for some students, then add cards quickly (word, Tab, translation, Enter).                                                                                                                                         |
| `ExamsPage`        | `src/pages/ExamsPage.tsx`        | `/teacher/exams`, teacher: every exam with level and status, each a link to its preview.                                                                                                                                                                    |
| `ExamPreviewPage`  | `src/pages/ExamPreviewPage.tsx`  | `/teacher/exams/$examId`, teacher: the exam section by section as students will see it (in a student-themed frame), plus the answers; jump to any section; publish a draft, or start a lesson on a published exam.                                          |
| `LessonsPage`      | `src/pages/LessonsPage.tsx`      | `/lessons`, any user: the open lessons they may join (refreshed every 5 s).                                                                                                                                                                                 |
| `LessonPage`       | `src/pages/LessonPage.tsx`       | `/lessons/$lessonId`: the live room. Sections, the synced recording, answers (own, or the room's in a shared lesson), Check; the teacher also sees everyone's answers, hands over control and ends the lesson. No timer.                                    |
| lesson parts       | `src/lesson/`                    | The room connection, the synced player and the start form; see `src/lesson/README.md`.                                                                                                                                                                      |
| exam components    | `src/exam/`                      | What every exam page shows (`ExamSection`); see `src/exam/README.md`.                                                                                                                                                                                       |
| shared components  | `src/components/`                | Our components used by several pages (`TextField`); see `src/components/README.md`.                                                                                                                                                                         |
| UI components      | `src/components/ui/`             | shadcn/ui components (`components.json`); see `src/components/ui/README.md`.                                                                                                                                                                                |
| design tokens      | `src/index.css`                  | Colours, type, spacing and radius of both themes (teacher, student); the only place for raw values.                                                                                                                                                         |
| theme              | `src/theme/`                     | Picks the theme by role; see `src/theme/README.md`.                                                                                                                                                                                                         |
| languages          | `src/i18n/`                      | Interface languages with Lingui (English, Ukrainian, Russian) and the language picker; see `src/i18n/README.md`.                                                                                                                                            |
| catalogs           | `src/locales/`                   | One PO catalog per language, written by `pnpm run i18n:extract`; the translators fill `msgstr`.                                                                                                                                                             |
| Lingui config      | `lingui.config.ts`               | Languages, catalog paths, the SWC extractor, PO origins without line numbers.                                                                                                                                                                               |
| CSS licences       | `cssLicenses.ts`                 | Vite plugin: adds the licence notices of packages imported only from CSS (Tailwind, tw-animate-css, shadcn) to `dist/licenses/frontend.txt`, which `build.license` fills from the JS bundle.                                                                |
| page states        | `src/components/states/`         | Loading, empty and failure states shared by every page; see `src/components/states/README.md`.                                                                                                                                                              |
| API client         | `src/api/`                       | Generated by orval from `openapi.json`; see `src/api/README.md`.                                                                                                                                                                                            |
| `openapi.json`     | `openapi.json`                   | The server's OpenAPI document, written by `server openapi`. Generated: never edit it by hand.                                                                                                                                                               |
| orval config       | `orval.config.ts`                | Input `openapi.json`, output TanStack Query hooks over `fetch`.                                                                                                                                                                                             |
| end-to-end tests   | `e2e/`                           | Playwright + axe + Impeccable's detector on every main page at 375 and 1440 px against the real server; see `e2e/README.md`.                                                                                                                                |

Every page is built from the shadcn components and Tailwind utilities on
the tokens (`docs/DESIGN.md`), works from 375 px (no sideways scroll) to
1440 px (a column of at most `max-w-5xl`), and puts every interface
string through Lingui; exam content is shown as it is.

Development: run `cargo run -p server` and `pnpm dev`; the dev server on
<http://localhost:5173> forwards `/api` (WebSockets included) to the server
on port 8080 (`API_TARGET` to change), so the session cookie works as on
one origin.

Scripts (`pnpm run <name>`; the gate calls them through `mise run web-*`):

| Script              | What it does                                                                                                                                                                              |
| ------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `dev`               | Dev server on <http://localhost:5173>                                                                                                                                                     |
| `build`             | Type check and production build into `dist/`                                                                                                                                              |
| `lint` / `lint:fix` | oxlint, warnings fail / safe fixes; includes `lingui/no-unlocalized-strings` (a JS plugin) for interface text outside Lingui, and `jsx-a11y` with our components mapped to their elements |
| `fmt` / `fmt:check` | oxfmt format / check                                                                                                                                                                      |
| `typecheck`         | `tsc -b` with `strict` and `noUncheckedIndexedAccess`                                                                                                                                     |
| `knip`              | Unused files, exports and dependencies (`knip.jsonc`: unused exports of the generated client are not reported)                                                                            |
| `e2e`               | Playwright + axe + Impeccable's detector (`e2e/README.md`); needs a database in `DATABASE_URL`, so run it as `mise run web-e2e`                                                           |
| `api:generate`      | orval, then oxfmt on its output; `mise run api-generate` first writes `openapi.json` and then calls it                                                                                    |
| `i18n:extract`      | Write the interface strings of `src/` into the PO catalogs, dropping obsolete ones; run it after changing a string                                                                        |
| `i18n:sync`         | Fail when the catalogs differ from what `i18n:extract` would write (`mise run i18n-sync`)                                                                                                 |
| `i18n:missing`      | Fail when a Ukrainian or Russian translation is empty (`mise run i18n-missing`)                                                                                                           |

`pnpm-workspace.yaml` records what dependencies may do during install
(pnpm 12 asks): the esbuild build script and the agent skills of
`@tanstack/react-router` are denied, with the reasons in the file.
