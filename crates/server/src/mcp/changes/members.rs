//! `set_test_students` and `set_group_students`, and their undo: students
//! added to or removed from a test or a group. A student who joined a test
//! stays in it (`docs/MCP.md`, "Dangers"); the extra minutes of a student
//! removed from a test are kept for the undo.

use std::collections::HashSet;

use serde_json::{Value, json};
use sqlx::PgConnection;

use super::{
    Change, GroupStudents, Named, TestStudents,
    outcome::{Context, Outcome, checked_name, server},
};
use crate::mcp::shared::{test_link, test_title};

/// The list of students a change is to.
#[derive(Debug, Clone, Copy)]
pub enum Roster {
    /// A test's students.
    Test(i64),
    /// A group's students.
    Group(i64),
}

/// A student removed, with the extra minutes they had in a test.
#[derive(Debug, Clone, Copy)]
struct Removed {
    /// The student.
    student: i64,
    /// The extra minutes; 0 in a group.
    extra_minutes: i16,
}

/// Makes `set_test_students`.
///
/// # Errors
///
/// The message for the model: no such test, a wrong name, a student who
/// joined, or the server's failure.
pub async fn of_test(
    connection: &mut PgConnection,
    context: &Context,
    input: &TestStudents,
) -> Result<Outcome, String> {
    let title = test_title(connection, input.test).await?;
    let mut outcome = changed(
        connection,
        Roster::Test(input.test),
        &input.add,
        &input.remove,
    )
    .await?;
    outcome.what = format!("test {title:?}: {}", outcome.what);
    outcome.link = Some(test_link(&context.app, input.test));
    Ok(outcome)
}

/// Makes `set_group_students`.
///
/// # Errors
///
/// The message for the model: no such group, a wrong name, or the
/// server's failure.
pub async fn of_group(
    connection: &mut PgConnection,
    input: &GroupStudents,
) -> Result<Outcome, String> {
    let name = sqlx::query_scalar!("SELECT name FROM groups WHERE id = $1", input.group)
        .fetch_optional(&mut *connection)
        .await
        .map_err(server("read a group"))?
        .ok_or_else(|| {
            format!(
                "no group has id {}: `list_students` lists the groups",
                input.group
            )
        })?;
    let mut outcome = changed(
        connection,
        Roster::Group(input.group),
        &input.add,
        &input.remove,
    )
    .await?;
    outcome.what = format!("group {name:?}: {}", outcome.what);
    Ok(outcome)
}

/// Adds `add` to `roster` and removes `remove`, after checking each name.
async fn changed(
    connection: &mut PgConnection,
    roster: Roster,
    add: &[Named],
    remove: &[Named],
) -> Result<Outcome, String> {
    if add.is_empty() && remove.is_empty() {
        return Err("give students to `add` or `remove`".to_owned());
    }
    let adding: HashSet<i64> = add.iter().map(|who| who.student).collect();
    if let Some(both) = remove.iter().find(|who| adding.contains(&who.student)) {
        return Err(format!(
            "student {} is both added and removed",
            both.student
        ));
    }
    let mut added = Vec::new();
    let mut names = (Vec::new(), Vec::new());
    for who in add {
        let name = checked_name(connection, who).await?;
        if insert(connection, roster, who.student, 0).await? {
            added.push(who.student);
            names.0.push(name);
        }
    }
    let mut removed = Vec::new();
    for who in remove {
        let name = checked_name(connection, who).await?;
        if joined(connection, roster, who.student).await? {
            return Err(format!(
                "{name} joined the test: a student who joined stays"
            ));
        }
        if let Some(gone) = delete(connection, roster, who.student).await? {
            removed.push(gone);
            names.1.push(name);
        }
    }
    let what = format!("added {}; removed {}", listed(&names.0), listed(&names.1));
    let back: Vec<Value> = (removed.iter())
        .map(|gone| json!({ "student": gone.student, "extra_minutes": gone.extra_minutes }))
        .collect();
    let removed_ids: Vec<i64> = removed.iter().map(|gone| gone.student).collect();
    let before = json!({ "in": back, "not_in": added });
    let after = json!({ "in": added, "not_in": removed_ids });
    Ok(Outcome::new(what, None, before, after))
}

/// `names` joined by commas, or "nobody".
fn listed(names: &[String]) -> String {
    if names.is_empty() {
        "nobody".to_owned()
    } else {
        names.join(", ")
    }
}

/// Whether `student` is in `roster`.
async fn member(
    connection: &mut PgConnection,
    roster: Roster,
    student: i64,
) -> Result<bool, String> {
    let found = match roster {
        Roster::Test(test) => {
            sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM assignment_students
                              WHERE assignment_id = $1 AND student_id = $2) AS "found!""#,
                test,
                student
            )
            .fetch_one(connection)
            .await
        }
        Roster::Group(group) => {
            sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM group_members
                              WHERE group_id = $1 AND student_id = $2) AS "found!""#,
                group,
                student
            )
            .fetch_one(connection)
            .await
        }
    };
    found.map_err(server("read the students"))
}

/// Whether `student` started `roster`'s test; never for a group.
async fn joined(
    connection: &mut PgConnection,
    roster: Roster,
    student: i64,
) -> Result<bool, String> {
    let Roster::Test(test) = roster else {
        return Ok(false);
    };
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM exam_attempts
                          WHERE assignment_id = $1 AND student_id = $2) AS "joined!""#,
        test,
        student
    )
    .fetch_one(connection)
    .await
    .map_err(server("read an attempt"))
}

/// Puts `student` in `roster` with `extra_minutes` in a test; whether
/// they were not in it.
///
/// # Errors
///
/// The message for the model when the database failed.
pub async fn insert(
    connection: &mut PgConnection,
    roster: Roster,
    student: i64,
    extra_minutes: i16,
) -> Result<bool, String> {
    let inserted = match roster {
        Roster::Test(test) => {
            sqlx::query!(
                "INSERT INTO assignment_students (assignment_id, student_id, extra_minutes)
             VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
                test,
                student,
                extra_minutes
            )
            .execute(connection)
            .await
        }
        Roster::Group(group) => {
            sqlx::query!(
                "INSERT INTO group_members (group_id, student_id) VALUES ($1, $2)
             ON CONFLICT DO NOTHING",
                group,
                student
            )
            .execute(connection)
            .await
        }
    };
    Ok(inserted.map_err(server("add a student"))?.rows_affected() == 1)
}

/// Takes `student` out of `roster`; what was removed, or `None` when they
/// were not in it.
async fn delete(
    connection: &mut PgConnection,
    roster: Roster,
    student: i64,
) -> Result<Option<Removed>, String> {
    let extra = match roster {
        Roster::Test(test) => {
            sqlx::query_scalar!(
                "DELETE FROM assignment_students WHERE assignment_id = $1 AND student_id = $2
             RETURNING extra_minutes",
                test,
                student
            )
            .fetch_optional(connection)
            .await
        }
        Roster::Group(group) => {
            sqlx::query_scalar!(
                "DELETE FROM group_members WHERE group_id = $1 AND student_id = $2
             RETURNING 0::smallint AS \"extra!\"",
                group,
                student
            )
            .fetch_optional(connection)
            .await
        }
    };
    Ok(extra
        .map_err(server("remove a student"))?
        .map(|extra_minutes| Removed {
            student,
            extra_minutes,
        }))
}

/// Puts the students of `set_test_students` or `set_group_students`
/// `change` back to `before`, while they are still `after`; what it did.
///
/// # Errors
///
/// The message for the model: changed since, or the server's failure.
pub async fn undo(
    connection: &mut PgConnection,
    change: &Change,
    before: &Value,
    after: &Value,
) -> Result<String, String> {
    let roster = match change {
        Change::SetTestStudents(input) => Roster::Test(input.test),
        Change::SetGroupStudents(input) => Roster::Group(input.group),
        _ => return Err("not a change of students".to_owned()),
    };
    let ids = |value: &Value| -> Vec<i64> {
        (value.as_array().into_iter().flatten())
            .filter_map(|each| each.as_i64().or_else(|| each["student"].as_i64()))
            .collect()
    };
    for student in ids(&after["in"]) {
        if !member(connection, roster, student).await? {
            return Err(format!("student {student} was removed since"));
        }
        if joined(connection, roster, student).await? {
            return Err(format!("student {student} joined the test since"));
        }
        delete(connection, roster, student).await?;
    }
    for back in before["in"].as_array().into_iter().flatten() {
        let student = back["student"].as_i64().unwrap_or_default();
        let extra =
            i16::try_from(back["extra_minutes"].as_i64().unwrap_or_default()).unwrap_or_default();
        if !insert(connection, roster, student, extra).await? {
            return Err(format!("student {student} was added again since"));
        }
    }
    Ok(format!(
        "the students before are back: removed {:?}, added {:?}",
        ids(&after["in"]),
        ids(&before["in"])
    ))
}
