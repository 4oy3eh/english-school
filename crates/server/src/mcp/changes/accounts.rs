//! `add_student` and its undo: a new student account without a password,
//! optionally into groups and tests. The batch shows the existing students
//! with a similar name before the owner approves it; the undo deletes the
//! account only while nobody has claimed it or started a test with it.

use serde_json::{Value, json};
use sqlx::PgConnection;

use super::{
    AddStudent, Change,
    members::{Roster, insert},
    outcome::{Outcome, server},
    similar::similar,
};
use crate::{
    auth::{CreateUserError, create_unclaimed_student},
    mcp::shared::test_title,
};

/// The most characters of a student's name.
pub const MAX_NAME: usize = 100;

/// Makes `add_student`.
///
/// # Errors
///
/// The message for the model: an empty, long or taken name, no such group
/// or test, or the server's failure.
pub async fn add(connection: &mut PgConnection, input: &AddStudent) -> Result<Outcome, String> {
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(format!("`name` is 1 to {MAX_NAME} characters"));
    }
    if let Some(taken) = account_named(connection, name).await? {
        return Err(format!("an account named {taken:?} exists already"));
    }
    let similar_names = similar_students(connection, name).await?;
    let student = create_unclaimed_student(&mut *connection, name)
        .await
        .map_err(|error| match error {
            CreateUserError::UsernameTaken => format!("an account named {name:?} exists already"),
            other => server("create a student")(other),
        })?;
    for group in &input.groups {
        group_exists(connection, *group).await?;
        insert(connection, Roster::Group(*group), student, 0).await?;
    }
    for test in &input.tests {
        test_title(connection, *test).await?;
        insert(connection, Roster::Test(*test), student, 0).await?;
    }
    let what = format!(
        "{name} added as student {student}, in {} groups and {} tests",
        input.groups.len(),
        input.tests.len()
    );
    let after = json!({
        "student": student, "name": name, "groups": input.groups, "tests": input.tests,
    });
    let mut outcome = Outcome::new(what, None, json!({ "student": null }), after);
    outcome.similar_names = similar_names;
    Ok(outcome)
}

/// The username of the account named `name`, case ignored, when one is.
async fn account_named(
    connection: &mut PgConnection,
    name: &str,
) -> Result<Option<String>, String> {
    sqlx::query_scalar!(
        "SELECT username FROM users WHERE lower(username) = lower($1)",
        name
    )
    .fetch_optional(connection)
    .await
    .map_err(server("read the accounts"))
}

/// The students whose name is similar to `name`.
async fn similar_students(
    connection: &mut PgConnection,
    name: &str,
) -> Result<Vec<String>, String> {
    let names = sqlx::query_scalar!(
        "SELECT username FROM users WHERE role = 'student' ORDER BY lower(username)"
    )
    .fetch_all(connection)
    .await
    .map_err(server("read the students"))?;
    Ok(names
        .into_iter()
        .filter(|other| similar(name, other))
        .collect())
}

/// Refuses a group that does not exist.
async fn group_exists(connection: &mut PgConnection, group: i64) -> Result<(), String> {
    let found = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM groups WHERE id = $1) AS "found!""#,
        group
    )
    .fetch_one(connection)
    .await
    .map_err(server("read a group"))?;
    if found {
        Ok(())
    } else {
        Err(format!(
            "no group has id {group}: `list_students` lists the groups"
        ))
    }
}

/// Deletes the account `add_student` made, while no student has claimed
/// it or started a test with it; what it did.
///
/// # Errors
///
/// The message for the model: in use since, or the server's failure.
pub async fn undo(
    connection: &mut PgConnection,
    change: &Change,
    after: &Value,
) -> Result<String, String> {
    if !matches!(change, Change::AddStudent(_)) {
        return Err("not a new student".to_owned());
    }
    let student = after["student"].as_i64().unwrap_or_default();
    let deleted = sqlx::query_scalar!(
        "DELETE FROM users
         WHERE id = $1 AND role = 'student' AND password_hash IS NULL
           AND NOT EXISTS (SELECT 1 FROM exam_attempts WHERE student_id = $1)
         RETURNING username",
        student
    )
    .fetch_optional(connection)
    .await;
    match deleted {
        Ok(Some(name)) => Ok(format!("the account of {name} is deleted")),
        Ok(None) => Err(format!(
            "student {student} picked the name or started a test since: the account stays"
        )),
        Err(sqlx::Error::Database(error)) if error.is_foreign_key_violation() => Err(format!(
            "student {student} is in use since (a deck or other work names them): the account \
             stays"
        )),
        Err(error) => Err(server("delete a new student")(error)),
    }
}
