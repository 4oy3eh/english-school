# web/src/students

The teacher's "Students" section (step 3.1a): the students' accounts and
the groups. `pages/StudentsPage.tsx` shows both, each with its button;
every change re-reads both lists.

| File                   | What it holds                                                                                                                                                                                                                                   |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `StudentTable.tsx`     | `StudentTable`: username and groups per student. A student whose logins wait after wrong passwords gets a badge and "Let in now" under the name (no column of its own, so a phone needs no sideways scroll); the row's menu has "New password". |
| `NewStudentDialog.tsx` | `NewStudentButton`: the button and the form of a new account. `PasswordField`: a new password in plain view, so the teacher can give it to the student.                                                                                         |
| `PasswordDialog.tsx`   | `PasswordDialog`: a new password for a student; the student is logged out everywhere.                                                                                                                                                           |
| `GroupTable.tsx`       | `GroupTable`: name, level and students per group; the menu edits the group or deletes it after asking ("Keep the group", "Delete the group").                                                                                                   |
| `GroupDialog.tsx`      | `NewGroupButton`, `EditGroupDialog`: one form for a group (name, level, a checkbox per student in a list that scrolls when long), saved all at once; a taken name is refused inside the dialog.                                                 |
| `levels.ts`            | `GROUP_LEVELS`, `isGroupLevel`: the Cambridge levels a group can study for (not the reasoning test).                                                                                                                                            |
| `refresh.ts`           | `useRefreshStudents` (re-reads the students and the groups), `MIN_PASSWORD_LENGTH`.                                                                                                                                                             |
