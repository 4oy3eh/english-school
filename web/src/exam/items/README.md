# exam/items

One component per item type: what the student sees and answers, and with
`showAnswers` the key and the marks (domain rule 1: the preview is the
student's view plus the answers). Every answer is a string held outside
the component (`FieldProps`): the section keeps it on the page, the lesson
room sends it to the room.

A colouring or a drawing is answered in a full-screen window, so a finger
on the picture never scrolls the page (the old version moved its drawing
there after an inline canvas trapped touches on phones). The page shows a
button with the picture and what is drawn so far. Strokes are SVG paths in
the picture's own pixels, under the picture, which is multiplied over them
(its white lets the colour through, its lines stay on top). The answer is
`{"w","h","strokes":[[[x,y],…],…]}` for a drawing (the old grader's
format) and `{"w","h","strokes":[{"colour","points"}]}` for a colouring.

| Item                                                                                                     | Where               | What it does                                                                                                                                                                         |
| -------------------------------------------------------------------------------------------------------- | ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `ItemView`, `ItemContext`                                                                                | `ItemView.tsx`      | Picks the component of an item's type; the context carries the exam id, `showAnswers`, whether writing takes an answer here, the pool letters and those other items took.            |
| `ChoiceItem`                                                                                             | `ChoiceItem.tsx`    | Single choice: a radio per option in the printed order; the key marked "correct", and whether options are shuffled for each student.                                                 |
| `GapItem`                                                                                                | `GapItem.tsx`       | A gap: picture, text field (number keyboard for numbers), the word to form beside it, the word limit; the accepted answers, misspellings and partial answers with their marks.       |
| `MatchingItem`                                                                                           | `MatchingItem.tsx`  | A choice of a pool letter; a letter taken by another item of a pool whose options fit once is disabled ("used" for screen readers).                                                  |
| `KeyWordItem`                                                                                            | `KeyWordItem.tsx`   | Key word transformation: the first sentence, the key word, the second sentence with the field in its gap, "Use between N and M words"; the answers split into halves (`              | `). |
| `WritingItem`                                                                                            | `WritingItem.tsx`   | Writing: the task, its points, the fewest words, a text area with a live word count; in a lesson a note instead of the field; the marking guide and who marks it.                    |
| `MarkRowItem`                                                                                            | `MarkRowItem.tsx`   | A row to mark: a checkbox labelled by the row, answer `1` or `0`; the key says "mark it" or "leave it unmarked".                                                                     |
| `ColourItem`                                                                                             | `ColourItem.tsx`    | Colouring: the task, the picture to colour (a brush per palette colour and an eraser); in a lesson the picture and a note; the key, the marks and "marked by the teacher".           |
| `DrawingItem`                                                                                            | `DrawingItem.tsx`   | Drawing: the task, the picture to draw on with a pen; in a lesson the picture and a note; the key drawn over the picture (zones, or the square and its lines) and the marks.         |
| `PictureAnswer`                                                                                          | `PictureAnswer.tsx` | The answer of a colouring or a drawing on the page: a button with the picture and the strokes; it opens `DrawDialog`, whose "Done" gives the answer string.                          |
| `DrawDialog`                                                                                             | `DrawDialog.tsx`    | The full-screen drawing window in the student theme: brushes (colouring), "Undo", "Clear", the picture as large as the window allows, "Close" (asks first after changes) and "Done". |
| `PictureStage`                                                                                           | `PictureStage.tsx`  | A picture with strokes under it and anything over it (the answer key).                                                                                                               |
| `usePen`, `Size`                                                                                         | `usePen.ts`         | Pointer handlers that draw strokes: mouse, finger or pen, one pointer at a time, close points skipped, new strokes refused at the caps with a note.                                  |
| `useNaturalSize`, `useFit`                                                                               | `usePictureBox.ts`  | A picture's size once loaded; the largest box of its shape that fits an element, following the element's size.                                                                       |
| `Picture`, `Stroke`, `parsePicture`, `answerOf`, `pathOf`                                                | `strokes.ts`        | Strokes and their answer strings: reads both formats, simplifies (Ramer–Douglas–Peucker) until the answer fits the old grader's caps, the SVG path of a stroke.                      |
| `FieldProps`, `TextField`, `PromptedField`, `Images`, `ItemMeta`, `Answer`, `CorrectMark`, `NotInLesson` | `parts.tsx`         | What the item components share: the field props, a text field that sends on blur or Enter, the prompt as a label, pictures, the marks line, the answer key.                          |
| `useDraft`                                                                                               | `useDraft.ts`       | The text being typed into a field whose answer lives outside it; an outside change shows while the user is not typing.                                                               |
