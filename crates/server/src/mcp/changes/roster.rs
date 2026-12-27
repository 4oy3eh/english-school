//! What `create_test` and `open_lesson` share: the students named and a
//! group's students now, the published exam and the papers chosen of it.

use std::collections::BTreeMap;

use sqlx::PgConnection;

use super::{
    Sitters,
    outcome::{checked_name, server},
};
use crate::{
    exams::{Exam, Which, content::from_text, load_exam, papers::Paper},
    mcp::shared::{failed, wire_name},
};

/// The students of `who` by id with their usernames, by username: each
/// named one checked against the name expected, then the group's.
///
/// # Errors
///
/// The message for the model: a wrong name, no such group, no students at
/// all, or the server's failure.
pub async fn students(
    connection: &mut PgConnection,
    who: &Sitters,
) -> Result<Vec<(i64, String)>, String> {
    let mut found = BTreeMap::new();
    for named in &who.students {
        let name = checked_name(connection, named).await?;
        found.insert(named.student, name);
    }
    if let Some(group) = who.group {
        let name = sqlx::query_scalar!("SELECT name FROM groups WHERE id = $1", group)
            .fetch_optional(&mut *connection)
            .await
            .map_err(server("read a group"))?;
        if name.is_none() {
            return Err(format!(
                "no group has id {group}: `list_students` lists the groups"
            ));
        }
        let members = sqlx::query!(
            "SELECT u.id, u.username FROM group_members m JOIN users u ON u.id = m.student_id
             WHERE m.group_id = $1 AND u.role = 'student'",
            group
        )
        .fetch_all(&mut *connection)
        .await
        .map_err(server("read a group"))?;
        found.extend(members.into_iter().map(|row| (row.id, row.username)));
    }
    if found.is_empty() {
        return Err("no students: give `students`, a `group` with students, or both".into());
    }
    let mut students: Vec<(i64, String)> = found.into_iter().collect();
    students.sort_by_key(|(_, name)| name.to_lowercase());
    Ok(students)
}

/// The published version of exam `id`.
///
/// # Errors
///
/// The message for the model: no such exam, nothing of it published, or
/// the server's failure.
pub async fn published(connection: &mut PgConnection, id: i64) -> Result<Exam, String> {
    let exam = load_exam(connection, id, Which::Published)
        .await
        .map_err(|error| failed("read an exam", &*error))?;
    if let Some(exam) = exam.filter(|exam| !exam.sections.is_empty()) {
        return Ok(exam);
    }
    let exists = sqlx::query_scalar!(r#"SELECT 1 AS "one!" FROM exams WHERE id = $1"#, id)
        .fetch_optional(&mut *connection)
        .await
        .map_err(server("read an exam"))?;
    Err(if exists.is_some() {
        format!(
            "exam {id} has nothing published: a teacher previews and publishes it in the app first"
        )
    } else {
        format!("no exam has id {id}: `find_exam_parts` and `list_tests` give exam ids")
    })
}

/// The papers of `exam`, in Cambridge order.
#[must_use]
pub fn papers_of(exam: &Exam) -> Vec<Paper> {
    exam.papers.iter().map(|paper| paper.paper).collect()
}

/// The minutes of `papers` of `exam` together, as a test of them gets
/// when it sets none.
#[must_use]
pub fn minutes_of(exam: &Exam, papers: &[Paper]) -> u16 {
    (exam.papers.iter())
        .filter(|paper| papers.contains(&paper.paper))
        .map(|paper| paper.minutes)
        .fold(0, u16::saturating_add)
}

/// The papers `given` by their names, each one of `exam`'s; every paper of
/// the exam when none is given.
///
/// # Errors
///
/// The message for the model: a name that is not a paper of the exam, with
/// the exam's papers.
pub fn chosen_papers(exam: &Exam, given: &[String]) -> Result<Vec<Paper>, String> {
    let all = papers_of(exam);
    if given.is_empty() {
        return Ok(all);
    }
    let names: Vec<String> = all.iter().map(wire_name).collect();
    given
        .iter()
        .map(|name| {
            from_text::<Paper>(name.trim())
                .ok()
                .filter(|paper| all.contains(paper))
                .ok_or_else(|| {
                    format!(
                        "{name:?} is not a paper of exam {}; its papers: {}",
                        exam.id,
                        names.join(", ")
                    )
                })
        })
        .collect()
}

/// `papers` by their names, joined with commas.
#[must_use]
pub fn paper_names(papers: &[Paper]) -> String {
    papers.iter().map(wire_name).collect::<Vec<_>>().join(", ")
}

/// The usernames of `students`, joined with commas.
#[must_use]
pub fn names(students: &[(i64, String)]) -> String {
    (students.iter())
        .map(|(_, name)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
