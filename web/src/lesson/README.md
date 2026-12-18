# lesson

The live lesson room on the web side: the connection to the room and the
recording that follows it. The page itself is `src/pages/LessonPage.tsx`.

| Item            | Where              | What it does                                                                                                                                                                                                                                          |
| --------------- | ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `useLessonRoom` | `useLessonRoom.ts` | Opens the room's WebSocket, keeps the latest snapshot, reconnects after a drop (1 s, 2 s, … up to 5 s) and sends `ClientMessage`s. The message types come from the generated client.                                                                  |
| `SyncedAudio`   | `SyncedAudio.tsx`  | A player that plays, stops and jumps with the room (more than 1.5 s off: it jumps). With control, its own buttons go to the room; without, it returns to the room's state. Offers "Turn on the sound" when the browser blocks playing before a click. |
| `StartLesson`   | `StartLesson.tsx`  | On a published exam's preview: students, answer mode and control, then opens the room and goes there.                                                                                                                                                 |

The page checks over HTTP first (`GET /api/lessons/{id}/exam`): a refused
WebSocket has no status a page can read, so a non-member would otherwise
retry forever.
