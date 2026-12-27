//! `student_tests`: every test of one student, newest first, with its
//! state, marks per part and the link of the work. The student is an id
//! or a part of the name; several matches come back as candidates.

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::{
    shared::{ToolResult, app_address, failed, like_escaped, local_time, wire_name, work_link},
    views::{SkillView, Total},
};
use crate::{AppState, results::table::test_results};

/// A student as the model names one.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Who {
    /// The student's id.
    Id(i64),
    /// A part of the username, any case.
    Name(String),
}

/// The input of `student_tests`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// The student: an id, or a part of the username.
    pub student: Who,
}

/// The answer of `student_tests`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The student, when one matched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub student: Option<StudentRef>,
    /// The students a name matched when it matched several: call again
    /// with one's id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<StudentRef>,
    /// The student's tests, newest first.
    pub tests: Vec<TestOfStudent>,
}

/// A student by id and username.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StudentRef {
    /// The student's id.
    pub student_id: i64,
    /// The username.
    pub username: String,
}

/// One test of the student.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TestOfStudent {
    /// The test's id.
    pub test_id: i64,
    /// Its title.
    pub title: String,
    /// When the student started, else when the test opens or starts; local.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// `not_started`, `answering`, `waiting` or `marked`.
    pub state: String,
    /// The marks that count, per part; none until marked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<SkillView>,
    /// Over every part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<Total>,
    /// The teacher's page of the work.
    pub link: String,
}

/// The tests of the student `params` names.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("find a student", &e))?;
    let mut found = (find(&mut connection, &params.student).await)
        .map_err(|error| failed("find a student", &error))?;
    let student = match found.len() {
        0 => return Err(no_match(&params.student)),
        1 => found.remove(0),
        _ => {
            return Ok(Json(Answer {
                student: None,
                candidates: found,
                tests: Vec::new(),
            }));
        }
    };
    let tests = (tests_of(&mut connection, student.student_id).await)
        .map_err(|error| failed("list a student's tests", &error))?;
    drop(connection);
    let app = app_address(state);
    let mut rows = Vec::with_capacity(tests.len());
    for (test_id, title, when_ms) in tests {
        let results = (test_results(state, test_id).await)
            .map_err(|error| failed("read a test's results", &*error))?;
        let Some(result) =
            (results.into_iter().flatten()).find(|result| result.student_id == student.student_id)
        else {
            continue;
        };
        rows.push(TestOfStudent {
            link: work_link(&app, test_id, student.student_id),
            test_id,
            title,
            when: when_ms.map(local_time),
            state: wire_name(&result.state),
            total: Total::of(&result.skills),
            skills: SkillView::all(&result.skills),
        });
    }
    Ok(Json(Answer {
        student: Some(student),
        candidates: Vec::new(),
        tests: rows,
    }))
}

/// The message for `who` matching no student.
fn no_match(who: &Who) -> String {
    match who {
        Who::Id(id) => format!("no student has id {id}: `list_students` finds one by name"),
        Who::Name(name) => {
            format!("no student's name contains \"{name}\": `list_students` lists them")
        }
    }
}

/// The students `who` matches, by username.
async fn find(connection: &mut PgConnection, who: &Who) -> Result<Vec<StudentRef>, sqlx::Error> {
    let (id, pattern) = match who {
        Who::Id(id) => (Some(*id), None),
        Who::Name(name) => (None, Some(format!("%{}%", like_escaped(name.trim())))),
    };
    let rows = sqlx::query!(
        "SELECT id, username FROM users
         WHERE role = 'student' AND ($1::bigint IS NULL OR id = $1)
           AND ($2::text IS NULL OR username ILIKE $2)
         ORDER BY lower(username)",
        id,
        pattern
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| StudentRef {
            student_id: row.id,
            username: row.username,
        })
        .collect())
}

/// Every test of `student`: id, title and when, newest first.
async fn tests_of(
    connection: &mut PgConnection,
    student: i64,
) -> Result<Vec<(i64, String, Option<i64>)>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT a.id, a.title,
                  (extract(epoch FROM coalesce(t.started_at, a.opens_at, a.starts_at))
                   * 1000)::bigint AS when_ms
           FROM assignment_students s
           JOIN assignments a ON a.id = s.assignment_id
           LEFT JOIN exam_attempts t
               ON t.assignment_id = s.assignment_id AND t.student_id = s.student_id
                   AND t.replaced_at IS NULL
           WHERE s.student_id = $1
           ORDER BY coalesce(t.started_at, a.opens_at, a.starts_at) DESC NULLS FIRST, a.id DESC"#,
        student
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| (row.id, row.title, row.when_ms))
        .collect())
}
