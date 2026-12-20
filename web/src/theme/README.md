# theme

Which of the two themes of `docs/DESIGN.md` the page shows. The tokens of
both live in `src/index.css`; this folder only picks one by setting
`data-theme` on `<html>`.

| Item           | Where      | What it does                                                                                         |
| -------------- | ---------- | ---------------------------------------------------------------------------------------------------- |
| `useRoleTheme` | `theme.ts` | Called by the root layout: `teacher` for a teacher, `student` for a student or anyone not logged in. |
