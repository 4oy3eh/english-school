//! `test_results`: the marks of one test per part and in total, for every
//! student or the students or group asked, each with the work's link.

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    shared::{ToolResult, app_address, failed, test_title, wire_name, work_link},
    views::{SkillView, Total},
};
use crate::{AppState, results::table::test_results};

/// The input of `test_results`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// The test's id, from `list_tests`.
    pub test_id: i64,
    /// Only these students, by id.
    pub student_ids: Option<Vec<i64>>,
    /// Only the students of this group, by id (`list_students` shows the
    /// groups).
    pub group_id: Option<i64>,
}

/// The answer of `test_results`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The test's id.
    pub test_id: i64,
    /// Its title.
    pub title: String,
    /// The students asked, by username.
    pub students: Vec<ResultRow>,
}

/// One student's result.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ResultRow {
    /// The student's id.
    pub student_id: i64,
    /// The username.
    pub username: String,
    /// `not_started`, `answering`, `waiting` (marked by the key, a person's
    /// marks wait) or `marked`.
    pub state: String,
    /// The marks that count, per part in exam order; none until marked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<SkillView>,
    /// Over every part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<Total>,
    /// The strongest integrity flag: `weak`, `medium` or `strong`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<String>,
    /// The strongest flag of your own integrity review: `low`, `medium` or
    /// `high`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claude_flag: Option<String>,
    /// The teacher's page of the work.
    pub link: String,
}

/// The results of test `params.test_id` for the students asked.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a test", &e))?;
    let title = test_title(&mut connection, params.test_id).await?;
    let members = match params.group_id {
        Some(group) => Some(group_members(&mut connection, group).await?),
        None => None,
    };
    drop(connection);
    let results = test_results(state, params.test_id)
        .await
        .map_err(|error| failed("read a test's results", &*error))?
        .unwrap_or_default();
    let app = app_address(state);
    let wanted = |id: i64| {
        (params.student_ids.as_ref()).is_none_or(|ids| ids.contains(&id))
            && members.as_ref().is_none_or(|members| members.contains(&id))
    };
    let students = (results.into_iter())
        .filter(|result| wanted(result.student_id))
        .map(|result| ResultRow {
            link: work_link(&app, params.test_id, result.student_id),
            state: wire_name(&result.state),
            skills: SkillView::all(&result.skills),
            total: Total::of(&result.skills),
            flag: result.flag.map(|flag| wire_name(&flag)),
            claude_flag: result.claude_flag.map(|flag| wire_name(&flag)),
            student_id: result.student_id,
            username: result.username,
        })
        .collect();
    let test_id = params.test_id;
    Ok(Json(Answer {
        test_id,
        title,
        students,
    }))
}

/// The students of group `group`, or the message for a group that does not
/// exist.
async fn group_members(
    connection: &mut sqlx::PgConnection,
    group: i64,
) -> Result<Vec<i64>, String> {
    let exists = sqlx::query_scalar!("SELECT 1 AS one FROM groups WHERE id = $1", group)
        .fetch_optional(&mut *connection)
        .await
        .map_err(|error| failed("read a group", &error))?;
    if exists.is_none() {
        return Err(format!(
            "no group has id {group}: `list_students` shows the groups"
        ));
    }
    sqlx::query_scalar!(
        "SELECT student_id FROM group_members WHERE group_id = $1",
        group
    )
    .fetch_all(connection)
    .await
    .map_err(|error| failed("read a group", &error))
}
