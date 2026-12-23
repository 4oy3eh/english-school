# exam

Components that show an exam, shared by every page that does: the
teacher's preview now, the lesson room and the student's view later. Domain
rule 1 asks the preview to render what students see, plus the answers, so
there is one component with a `showAnswers` switch, not two.

| Item                         | Where                  | What it does                                                                                                                                                                                                                                                                                                                                                    |
| ---------------------------- | ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ExamSection`, `Answering`   | `ExamSection.tsx`      | One section, the teacher's (`Section`) or a student's test's (`StudentSection`, no keys): its title (with a "Use of English" badge when its marks count there), its stimulus, then each item (`id="question-<item id>"`). `showAnswers` adds the answer key and the marks of a section that has them. Without `answering`, answers typed here stay on the page. |
| `StimulusView`               | `Stimulus.tsx`         | The passage, recording (after its instructions clip), pictures or matching pool; a pool with pictures is a grid with each picture above its word, a pool with its own recording plays it first.                                                                                                                                                                 |
| `assetUrl`, `IMAGE`          | `assets.ts`            | URL of an exam's picture or recording; the classes of an exam picture.                                                                                                                                                                                                                                                                                          |
| `items/`                     | `items/`               | One component per item type and the parts they share (see its README).                                                                                                                                                                                                                                                                                          |
| `SectionNav`                 | `SectionNav.tsx`       | The section list as buttons, the current one marked (`aria-current`), a checked one with an icon and a word, one to fix (the editor) with an icon and "to fix"; a wrapping row on a phone, a column from `md` up. With a `group` per entry (the preview passes the paper), the sections are listed under its name. Used by the preview and the lesson room.     |
| `ExamHeader`                 | `ExamHeader.tsx`       | The top of an exam's pages: the breadcrumb, the title (`h1`), level and year, and the tabs "Preview" and "Edit".                                                                                                                                                                                                                                                |
| `LEVEL_NAMES`                | `levels.ts`            | The Cambridge name of each level (`A2_KEY` → "A2 Key").                                                                                                                                                                                                                                                                                                         |
| `PAPER_NAMES`, `minutesText` | `papers.ts`            | Cambridge's name of each paper ("Reading & Writing"), never translated; minutes in the interface language through `Intl` ("60 min", "60 мин").                                                                                                                                                                                                                  |
| `PaperMinutesForm`           | `PaperMinutesForm.tsx` | The preview's "Papers and minutes": a field per paper (1–600), the whole test as their sum, "Save the minutes" and "Saved".                                                                                                                                                                                                                                     |

A draft of an explanation (`../explanations/`) shows its section with one
item and passes `start`, the item's number, so the list numbers it as in
the exam. The preview passes `itemExtra` with the item's approved
explanation.

A teacher reading a student's work (`../results/`) passes `answering`
with `readOnly`: text fields show the answers read only at full contrast
instead of greyed out, and the section list marks a section with a task
to mark (`toMark`: an icon and "to mark").

In the lesson room the same component gets three optional props:
`answering` (the answers come from the room and changes go to it; a text
field is sent on Enter or when it loses focus; `openTasks: false`, so
writing shows without a field), `renderAudio` (the room's synced player
instead of the plain one) and `itemExtra` (the teacher's list of
everyone's answers under each item).

Pictures and recordings come from `GET /api/exams/{id}/assets/{name}`; the
audio player can seek because the server answers Range requests.

Built from the shadcn components (radio group, select, input, textarea,
checkbox, badge) and the tokens; the answer key is an icon and the word
"Answer" or "correct", never colour alone. Exam content (titles, texts,
questions, options, keys) is shown as it is, never translated; only the
words around it go through Lingui. The preview wraps the section in
`data-theme="student"`, so the teacher sees the student's sizes.
