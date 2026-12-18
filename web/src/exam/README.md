# exam

Components that show an exam, shared by every page that does: the
teacher's preview now, the lesson room and the student's view later. Domain
rule 1 asks the preview to render what students see, plus the answers, so
there is one component with a `showAnswers` switch, not two.

| Item          | Where             | What it does                                                                                                                                                                                                                |
| ------------- | ----------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ExamSection` | `ExamSection.tsx` | One section: its stimulus (text, recording, pictures, matching pool), then each item with its input (radio buttons, a text field or a letter list). `showAnswers` adds the answer key. Answers typed here stay on the page. |
| `LEVEL_NAMES` | `levels.ts`       | The Cambridge name of each level (`A2_KEY` → "A2 Key").                                                                                                                                                                     |

In the lesson room the same component gets three optional props:
`answering` (the answers come from the room and changes go to it; a gap
is sent on Enter or when it loses focus), `renderAudio` (the room's synced
player instead of the plain one) and `itemExtra` (the teacher's list of
everyone's answers under each item).

Pictures and recordings come from `GET /api/exams/{id}/assets/{name}`; the
audio player can seek because the server answers Range requests. Item types
the server marks `unsupported` (writing, colouring) show a placeholder.
