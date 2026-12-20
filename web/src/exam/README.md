# exam

Components that show an exam, shared by every page that does: the
teacher's preview now, the lesson room and the student's view later. Domain
rule 1 asks the preview to render what students see, plus the answers, so
there is one component with a `showAnswers` switch, not two.

| Item                       | Where             | What it does                                                                                                                                                                                                                |
| -------------------------- | ----------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ExamSection`, `Answering` | `ExamSection.tsx` | One section: its title (with a "Use of English" badge when its marks count there), its stimulus, then each item. `showAnswers` adds the answer key and the marks. Without `answering`, answers typed here stay on the page. |
| `StimulusView`             | `Stimulus.tsx`    | The passage, recording (after its instructions clip), pictures or matching pool; a pool with pictures is a grid with each picture above its word, a pool with its own recording plays it first.                             |
| `assetUrl`, `IMAGE`        | `assets.ts`       | URL of an exam's picture or recording; the classes of an exam picture.                                                                                                                                                      |
| `items/`                   | `items/`          | One component per item type and the parts they share (see its README).                                                                                                                                                      |
| `SectionNav`               | `SectionNav.tsx`  | The section list as buttons, the current one marked (`aria-current`), a checked one with an icon and a word; a wrapping row on a phone, a column from `md` up. Used by the preview and the lesson room.                     |
| `LEVEL_NAMES`              | `levels.ts`       | The Cambridge name of each level (`A2_KEY` → "A2 Key").                                                                                                                                                                     |

In the lesson room the same component gets three optional props:
`answering` (the answers come from the room and changes go to it; a text
field is sent on Enter or when it loses focus; `openTasks: false`, so
writing shows without a field), `renderAudio` (the room's synced player
instead of the plain one) and `itemExtra` (the teacher's list of
everyone's answers under each item).

Pictures and recordings come from `GET /api/exams/{id}/assets/{name}`; the
audio player can seek because the server answers Range requests.
Colouring and drawing show a placeholder until their canvas (step 2.1b).

Built from the shadcn components (radio group, select, input, textarea,
checkbox, badge) and the tokens; the answer key is an icon and the word
"Answer" or "correct", never colour alone. Exam content (titles, texts,
questions, options, keys) is shown as it is, never translated; only the
words around it go through Lingui. The preview wraps the section in
`data-theme="student"`, so the teacher sees the student's sizes.
