//! `list_students`: students with their groups, found by a part of the
//! name, by a group, or as the classmates of a student; and every group.

use std::collections::HashMap;

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::shared::{ToolResult, failed, like_escaped, student_name};
use crate::{AppState, db};

/// The input of `list_students`; the filters given must all hold.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// A part of the username, any case.
    pub name: Option<String>,
    /// Only the members of this group, by id.
    pub group_id: Option<i64>,
    /// Only the classmates of this student (by id): everyone else in the
    /// student's groups.
    pub classmates_of: Option<i64>,
}

/// The answer of `list_students`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The students found, by username.
    pub students: Vec<StudentRow>,
    /// Every group, by name, for the group filters of the tools.
    pub groups: Vec<GroupRow>,
}

/// One student.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StudentRow {
    /// The student's id, for the other tools.
    pub student_id: i64,
    /// The username.
    pub username: String,
    /// The student's groups, by name.
    pub groups: Vec<String>,
}

/// One group.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GroupRow {
    /// The group's id.
    pub group_id: i64,
    /// Its name.
    pub name: String,
    /// Its level, such as `A2_KEY`.
    pub level: String,
    /// How many students it has.
    pub students: i64,
}

/// The students `params` asks for, with every group.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("list students", &e))?;
    if let Some(student) = params.classmates_of {
        student_name(&mut connection, student).await?;
    }
    let read = async {
        let students = matching(&mut connection, &params).await?;
        let mut memberships = memberships(&mut connection).await?;
        let groups = groups(&mut connection).await?;
        let students = (students.into_iter())
            .map(|(student_id, username)| StudentRow {
                groups: memberships.remove(&student_id).unwrap_or_default(),
                student_id,
                username,
            })
            .collect();
        Ok::<_, db::Error>(Answer { students, groups })
    };
    read.await
        .map(Json)
        .map_err(|error| failed("list students", &*error))
}

/// The id and username of every student `params` matches, by username.
async fn matching(
    connection: &mut PgConnection,
    params: &Params,
) -> Result<Vec<(i64, String)>, sqlx::Error> {
    let pattern = (params.name.as_deref()).map(|name| format!("%{}%", like_escaped(name.trim())));
    let rows = sqlx::query!(
        r#"SELECT u.id, u.username FROM users u
           WHERE u.role = 'student'
             AND ($1::text IS NULL OR u.username ILIKE $1)
             AND ($2::bigint IS NULL OR EXISTS (
                 SELECT 1 FROM group_members m WHERE m.student_id = u.id AND m.group_id = $2))
             AND ($3::bigint IS NULL OR (u.id <> $3 AND EXISTS (
                 SELECT 1 FROM group_members m
                 JOIN group_members o ON o.group_id = m.group_id
                 WHERE m.student_id = u.id AND o.student_id = $3)))
           ORDER BY lower(u.username)"#,
        pattern,
        params.group_id,
        params.classmates_of
    )
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.username)).collect())
}

/// The names of each student's groups, by student.
async fn memberships(
    connection: &mut PgConnection,
) -> Result<HashMap<i64, Vec<String>>, sqlx::Error> {
    let rows = sqlx::query!(
        "SELECT m.student_id, g.name FROM group_members m
         JOIN groups g ON g.id = m.group_id
         ORDER BY lower(g.name)"
    )
    .fetch_all(connection)
    .await?;
    let mut by_student: HashMap<i64, Vec<String>> = HashMap::new();
    for row in rows {
        by_student.entry(row.student_id).or_default().push(row.name);
    }
    Ok(by_student)
}

/// Every group with how many students it has, by name.
async fn groups(connection: &mut PgConnection) -> Result<Vec<GroupRow>, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT g.id, g.name, g.level,
                  (SELECT count(*) FROM group_members m WHERE m.group_id = g.id) AS "students!"
           FROM groups g ORDER BY lower(g.name)"#
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| GroupRow {
            group_id: row.id,
            name: row.name,
            level: row.level,
            students: row.students,
        })
        .collect())
}
