# exam/items

One component per item type: what the student sees and answers, and with
`showAnswers` the key and the marks (domain rule 1: the preview is the
student's view plus the answers). Every answer is a string held outside
the component (`FieldProps`): the section keeps it on the page, the lesson
room sends it to the room.

| Item                                                                                                     | Where              | What it does                                                                                                                                                                   |
| -------------------------------------------------------------------------------------------------------- | ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `ItemView`, `ItemContext`                                                                                | `ItemView.tsx`     | Picks the component of an item's type; the context carries the exam id, `showAnswers`, whether writing takes an answer here, the pool letters and those other items took.      |
| `ChoiceItem`                                                                                             | `ChoiceItem.tsx`   | Single choice: a radio per option in the printed order; the key marked "correct", and whether options are shuffled for each student.                                           |
| `GapItem`                                                                                                | `GapItem.tsx`      | A gap: picture, text field (number keyboard for numbers), the word to form beside it, the word limit; the accepted answers, misspellings and partial answers with their marks. |
| `MatchingItem`                                                                                           | `MatchingItem.tsx` | A choice of a pool letter; a letter taken by another item of a pool whose options fit once is disabled ("used" for screen readers).                                            |
| `KeyWordItem`                                                                                            | `KeyWordItem.tsx`  | Key word transformation: the first sentence, the key word, the second sentence with the field in its gap, "Use between N and M words"; the answers split into halves (`        | `). |
| `WritingItem`                                                                                            | `WritingItem.tsx`  | Writing: the task, its points, the fewest words, a text area with a live word count; in a lesson a note instead of the field; the marking guide and who marks it.              |
| `MarkRowItem`                                                                                            | `MarkRowItem.tsx`  | A row to mark: a checkbox labelled by the row, answer `1` or `0`; the key says "mark it" or "leave it unmarked".                                                               |
| `FieldProps`, `TextField`, `PromptedField`, `Images`, `ItemMeta`, `Answer`, `CorrectMark`, `NotInLesson` | `parts.tsx`        | What the item components share: the field props, a text field that sends on blur or Enter, the prompt as a label, pictures, the marks line, the answer key.                    |
| `useDraft`                                                                                               | `useDraft.ts`      | The text being typed into a field whose answer lives outside it; an outside change shows while the user is not typing.                                                         |
