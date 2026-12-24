# web/src/assignments

Tests (step 3.1b): an exam from the bank given to chosen students in a
window of time. The interface says "test"; the code says "assignment", as
the server does (`crates/server/src/assignments/`). The teacher's pages are
`pages/TestsPage.tsx` (the list, `/teacher/tests`) and
`pages/TestFormPage.tsx` (`NewTestPage` at `/teacher/tests/new`,
`EditTestPage` at `/teacher/tests/$testId`, under the tabs "Test ·
Results" of `../results/`); the student's is
`pages/MyTestsPage.tsx` (`/tests`: each test with "Start", which asks
first, since the time starts with it, and opens the test; "Continue the
test" for a started one, also one waiting for minutes the teacher gave;
"finished" once over). The test itself is `src/runner/`.

| File                 | What it holds                                                                                                                                                                                                                                                                                          |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `TestTable.tsx`      | `TestTable`: per test its title (a link to its form) over its exam, the window, the minutes, how many students started and a link to the results with how many works wait for marks; the menu edits it or deletes it after asking. A test someone started is refused inside the dialog.                |
| `TestForm.tsx`       | `TestForm`: the whole form, saved at once with "Save the test", then back to the list. What is missing shows after the first try ("Choose an exam."); the server's refusals show under the form.                                                                                                       |
| `TestFields.tsx`     | `ExamFields` (the published exam and a checkbox per paper with its minutes; both locked once a student started), `MinutesField` (the exam's minutes of the papers unless typed, and "Use the exam's time"), `WindowFields` (two `datetime-local` fields).                                              |
| `StudentPicker.tsx`  | `StudentPicker`: students found by level, then group (filters of the groups' levels and of the groups at the level), a checkbox each and "Choose all shown". Groups are only a way to find students: the test keeps the students chosen.                                                               |
| `ChosenStudents.tsx` | `ChosenStudents`: the chosen students, each with extra minutes, where the attempt stands and "take out" (neither for a student who started; "Give time" instead).                                                                                                                                      |
| `GiveTime.tsx`       | `AttemptState` (not started; answering, 12 min left; 10 min given, not started yet; handed in; time is up), `GiveTimeButton` (a dialog with the minutes, 1–600; the server's refusal inside).                                                                                                          |
| `draft.ts`           | `TestDraft` (the form's state), `draftOf`, `examMinutes`, `problemOf` (the first thing missing), `inputOf` (the body of the save; minutes equal to the exam's are sent as `null`, so the test follows the exam's minutes), `MAX_MINUTES`.                                                              |
| `times.ts`           | `toLocalInput` and `fromLocalInput` between RFC 3339 and a `datetime-local` value in the browser's time zone; `scheduleText`: when a test is sat in the interface language, its window as one range ("22 Dec, 09:00 – 11:00") or an on-site test's start ("–" while it waits for the teacher's start). |
