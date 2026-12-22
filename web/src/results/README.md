# web/src/results

The teacher's results of a test (step 3.3c): a row per student, and one
student's work with the answers beside the key, where the teacher sets
marks by hand; the report of a work to print, with the Cambridge scale
(step 3.3d). The server's side is `crates/server/src/results/`; the
rules of these screens are in `docs/DESIGN.md`, "Results". The pages are
`pages/TestResultsPage.tsx`: `TestResultsPage` (`/teacher/tests/$testId/results`)
and `StudentWorkPage` (`/teacher/tests/$testId/results/$studentId`), and
`pages/ReportPage.tsx`: `ReportPage`
(`/teacher/tests/$testId/results/$studentId/report`, outside the shell).

| File                | What it holds                                                                                                                                                                                                                                                                                                                         |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `TestHeader.tsx`    | `TestBreadcrumb` (Tests › … › the page; its links never `aria-current` below their page), `TestTabs` ("Test" and "Results"), `TestHeader` (breadcrumb, `h1`, tabs) for a saved test's pages.                                                                                                                                          |
| `ResultsTable.tsx`  | `ResultsTable`: the students, the work that waits first: the username (a link to the work once started), where it stands, the marks over every skill and from `lg` up a column per skill.                                                                                                                                             |
| `WorkView.tsx`      | `WorkView`: the marks over the work and how many are still to mark (or that the student answers), the `SkillsTable`, the section list, and the section in the student's theme with the key and the answers read only; under each item its `MarkPanel`. The teacher's changes go out one at a time and their answer replaces the work. |
| `MarkPanel.tsx`     | `MarkPanel`: an item's marks as an icon and a word, `NoteText` (why the key gave them), "Marked by you", the "choose one" role, and the controls: "Mark right" / "Mark wrong", a marks field with "Save the mark", "Use the key's mark", "Count this task instead", `AddToKey`. `MarkChange`, `Marking`.                              |
| `AddToKey.tsx`      | `AddToKey` under a gap the key marked down: "Add this answer to the key" asks first in a `ConfirmDialog` (the exam is published again, other students get the mark), shows the server's refusal inside it with a link to the editor where that helps, and then says how many other students it counted for. `KeyAnswer`.              |
| `SkillsTable.tsx`   | `SkillsTable`: the marks by skill and in all ("23 of 30 · 77 %"); for an exam with a Cambridge scale also each skill's approximate score and CEFR level ("below 82", "after the marking"), the overall one or why there is none, and a note on what the scale is. On the work page and in the report.                                 |
| `WritingReport.tsx` | `WritingReport`: the report's writing, each task written or counting: the task, the student's text, its words and its mark ("Not counted" for the task of a "choose one" group that does not count).                                                                                                                                  |
| `marks.ts`          | `totalOf` (marks over skills), `marksText` and `percentText` in the interface language, `waitingFirst` (the table's order).                                                                                                                                                                                                           |
