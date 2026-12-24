# students

The teacher's "Students" section (step 3.1a): student accounts and groups of
students. Every route is for teachers only: `401` without a session, `403`
for a student.

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The routes below with their OpenAPI operations. |
| `Student`, `NewStudent`, `NewPassword` | `accounts.rs` | A student with their groups, whether their logins wait and whether they have a password; a new account (the password may be left out); a new password. |
| `Group`, `GroupInput` | `groups.rs` | A group with its level and students; a group as it is saved (every field at once). |

Routes:

| Route | Answer |
|---|---|
| `GET /api/students` | Every student by username: `id`, `username`, `group_ids`, `locked` (logins wait after failures, `crate::throttle`), `has_password` |
| `POST /api/students` | `{"username", "password"}`, the password may be left out (the student sets it on a test's link, step 5.1i); `201 {"id"}`, `409` for a taken username (case ignored), `422` for an empty username or a password under 8 characters |
| `PUT /api/students/{id}/password` | `{"password"}`; `204`, ends the student's sessions and lifts the wait; `404` for an id that is not a student, `422` for a short password |
| `DELETE /api/students/{id}/password` | Frees the name: `204`, the password goes and the student's sessions end, the name may be picked again on a test's link; `404` for an id that is not a student |
| `DELETE /api/students/{id}/lock` | `204`: the student may log in now; `404` for an id that is not a student |
| `GET /api/groups` | Every group by name: `id`, `name`, `level`, `student_ids` |
| `POST /api/groups` | `{"name", "level", "student_ids"}`; `201 {"id"}`, `409` for a taken name (case ignored), `422` for an empty name, the `IQ` level or an id that is not a student (nothing is written) |
| `PUT /api/groups/{id}` | The same body; `204`, `404`, `409`, `422` |
| `DELETE /api/groups/{id}` | `204`; the students keep their accounts; `404` |

- A group belongs to the school, like an exam: every teacher sees and
  changes every group (owner, 2026-12-21).
- A teacher creates an account and gives the student the password, or
  leaves it out and the student makes it up when picking their name from a
  test's link (`crate::assignments`, step 5.1i); there is no sign-up. `server create-user` still creates teachers.
