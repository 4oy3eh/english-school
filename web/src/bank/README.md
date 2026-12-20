# web/src/bank

The exam bank (step 2.3a): the teacher finds an exam among all of the
school's, and unpublishes or deletes one. `pages/ExamsPage.tsx` shows the
filters above the table; the preview (`pages/ExamPreviewPage.tsx`) reuses
the unpublish dialog.

| File              | What it holds                                                                                                                                                                                                                                                                                 |
| ----------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `bankSearch.ts`   | `BankSearch`: the search, the level, year and status filters and the sort, kept in the page address (`?q=…&level=…&year=…&status=…&sort=…`), so coming back from a preview shows the same list; `validateBankSearch` drops what is not valid; `applyBankSearch` filters and sorts; `yearsOf`. |
| `BankFilters.tsx` | `BankFilters`: the search field and the four selects, each with a visible label; only the levels and years the bank has are offered, "No year" when an exam has none.                                                                                                                         |
| `ExamActions.tsx` | `ExamActions`: the menu of one exam's row: "Unpublish" for a published exam, "Delete" (off, with the reason, once students answered it).                                                                                                                                                      |
| `ExamDialogs.tsx` | `UnpublishDialog`, `DeleteDialog`: the question before each step (docs/DESIGN.md, "Dialogs"); when the server refuses (a lesson on the exam is open, students answered it), the reason shows inside the dialog.                                                                               |

The filters run in the browser over the whole list: a school has tens of
exams, not thousands. Covered by `web/e2e/bank.spec.ts` and by the "exams"
row of `web/e2e/pages.spec.ts`.
