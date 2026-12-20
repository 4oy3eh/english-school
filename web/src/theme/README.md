# theme

Which of the two themes of `docs/DESIGN.md` the page shows. The tokens of
both live in `src/index.css`; this folder only picks one by setting
`data-theme` on `<html>`. A page may also put `data-theme="student"` on an
inner element (the exam preview's student frame); the tokens follow it.

| Item              | Where      | What it does                                                                                                                          |
| ----------------- | ---------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `applySavedTheme` | `theme.ts` | Called by `main.tsx` before the first render: the theme of the last visit (kept in `localStorage`), else `student`.                   |
| `useRoleTheme`    | `theme.ts` | Called by the root layout: `teacher` for a teacher, `student` for a student or anyone not logged in; remembers it for the next visit. |
