# web/src/bank

The exam bank (step 2.3): the teacher finds an exam among all of the
school's, imports a new one with its files, copies one as a new draft
(step 2.4c), exports one as a `.zip`, and unpublishes or deletes one. `pages/ExamsPage.tsx` shows the
filters above the table; the preview (`pages/ExamPreviewPage.tsx`) reuses
the unpublish dialog. The question dialog, the file button and the
labelled select are shared from `components/`.

| File                   | What it holds                                                                                                                                                                                                                                                                                                                                                                 |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `bankSearch.ts`        | `BankSearch`: the search, the level, year and status filters and the sort, kept in the page address (`?q=…&level=…&year=…&status=…&sort=…`), so coming back from a preview shows the same list; `validateBankSearch` drops what is not valid; `applyBankSearch` filters and sorts; `yearsOf`.                                                                                 |
| `BankFilters.tsx`      | `BankFilters`: the search field and the four selects, each with a visible label; only the levels and years the bank has are offered, "No year" when an exam has none.                                                                                                                                                                                                         |
| `ExamActions.tsx`      | `ExamActions`: the menu of one exam's row: "Copy as a draft", "Export (.zip)" (it says the answer key is inside), "Unpublish" for a published exam, "Delete" (off, with the reason, once students answered it).                                                                                                                                                               |
| `ExamDialogs.tsx`      | `UnpublishDialog`, `DeleteDialog`: the question before each step (docs/DESIGN.md, "Dialogs"); when the server refuses (a lesson on the exam is open, students answered it), the reason shows inside the dialog.                                                                                                                                                               |
| `useCopyAsDraft.ts`    | `useCopyAsDraft`: copies an exam (`POST /api/exams/{id}/copy`) without a question, since nothing that exists changes, and opens the copy in the editor.                                                                                                                                                                                                                       |
| `CopyFailedDialog.tsx` | `CopyFailedDialog`: what to do when the server refused a copy.                                                                                                                                                                                                                                                                                                                |
| `ImportDialog.tsx`     | `ImportButton`: the button and the import dialog. The exam file, then single files or a whole folder through hidden file controls; sizes and a `.zip` chosen as the exam file are caught before sending; a refusal shows a translated sentence and the server's reason. A draft whose files were all used opens in the preview, else the dialog lists the unused files first. |
| `importFiles.ts`       | `mergeAssets` (the chosen files and a folder's pictures and recordings, one per name), `checkSizes` against the server's limits (50 MB a file, 300 MB in all), `isZip`, `sizeText`.                                                                                                                                                                                           |

The filters run in the browser over the whole list: a school has tens of
exams, not thousands. Covered by `web/e2e/bank.spec.ts` and by the "exams"
row of `web/e2e/pages.spec.ts`.
