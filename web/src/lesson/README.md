# lesson

The live lesson room on the web side: the connection to the room, the
recording that follows it, and the teacher's screen of a mock exam (step
5.1e). The page itself is `src/pages/LessonPage.tsx`; for the teacher of a
room on a test (`assignment_id`) it shows `MockExamTeacher`.

| Item                                        | Where                 | What it does                                                                                                                                                                                                                                          |
| ------------------------------------------- | --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `useLessonRoom`                             | `useLessonRoom.ts`    | Opens the room's WebSocket, keeps the latest snapshot, reconnects after a drop (1 s, 2 s, … up to 5 s) and sends `ClientMessage`s. The message types come from the generated client.                                                                  |
| `SyncedAudio`                               | `SyncedAudio.tsx`     | A player that plays, stops and jumps with the room (more than 1.5 s off: it jumps). With control, its own buttons go to the room; without, it returns to the room's state. Offers "Turn on the sound" when the browser blocks playing before a click. |
| `StartLesson`                               | `StartLesson.tsx`     | On a published exam's preview: the students, then "Together" (who has control) or "Mock exam" (`MockExamFields`), opens the room and goes there.                                                                                                      |
| `MockExamFields`                            | `MockExamFields.tsx`  | The papers, the minutes (the exam's unless typed) and "You lead the parts" of a mock exam; its time starts with "Start now" in the lesson.                                                                                                            |
| `MockExam`, `paperMinutes`, `mockExamReady` | `mockExam.ts`         | The mock exam's settings in the form, the exam's minutes of the chosen papers, and whether it can open.                                                                                                                                               |
| `MockExamTeacher`                           | `MockExamTeacher.tsx` | The teacher's screen of a mock exam: when the test starts or started, "Start now" (asks first), "Stop the exam" (asks first, then "Handed in: N."), "End the lesson", the room's refusal, the student rows and the part shown.                        |
| `StudentRows`                               | `StudentRows.tsx`     | A row per student: online, the time (counted down on the page from the last snapshot), the part on screen, questions answered of all and per part, "Give time".                                                                                       |
| `ShownPart`                                 | `ShownPart.tsx`       | "You lead the parts" (`set_pace`), the part shown (`go_to`) and that part, read only, with its recording in the teacher's player (`track` messages to the room).                                                                                      |
| `EndLesson`                                 | `EndLesson.tsx`       | "End the lesson", asked again in a dialog.                                                                                                                                                                                                            |

The page checks over HTTP first (`GET /api/lessons/{id}/exam`): a refused
WebSocket has no status a page can read, so a non-member would otherwise
retry forever.
