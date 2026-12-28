//! `integrity_flags`: a cheap screening pass over a test before an
//! integrity review. Per attempt, the signs it tripped
//! (`integrity::timeline::screening`), each with its tier and numbers;
//! one line per clean attempt. The raw events of a test are some hundred
//! thousand tokens; this answer is a few hundred per flagged attempt.

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::shared::{ToolResult, app_address, failed, fence_id, fenced, test_title, work_link};
use crate::{
    AppState,
    integrity::timeline::{
        Data,
        load::load_test,
        screening::{Extra, Flag, Tier, load_extra, screen},
    },
};

/// The input of `integrity_flags`.
#[derive(Debug, Deserialize, JsonSchema)]
#[expect(
    clippy::struct_field_names,
    reason = "the ids are named as in every other tool's input"
)]
pub struct Params {
    /// The test's id.
    pub test_id: i64,
    /// Only this student, by id.
    pub student_id: Option<i64>,
    /// Only the students of this group, by id.
    pub group_id: Option<i64>,
}

/// The answer of `integrity_flags`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The test's id.
    pub test_id: i64,
    /// The test's title.
    pub title: String,
    /// Attempts screened.
    pub screened: usize,
    /// Attempts compared with: of this test, and of other tests sharing
    /// questions with it.
    pub peers: Peers,
    /// The id of the `<student-text-ID>` tags around the refused texts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fence: Option<String>,
    /// The attempts with a sign, those with an annul first.
    pub flagged: Vec<Flagged>,
    /// The attempts with none: `username (student id)`.
    pub clean: Vec<String>,
}

/// How many attempts the numbers are compared with.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Peers {
    /// Attempts of this test.
    pub same_test: usize,
    /// Attempts of other tests sharing questions by content.
    pub other_tests: usize,
}

/// An attempt with signs.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Flagged {
    /// The student's id.
    pub student_id: i64,
    /// The username.
    pub username: String,
    /// The strongest tier among its signs.
    pub tier: Tier,
    /// Its signs, annul first.
    pub flags: Vec<Flag>,
    /// The teacher's page of the work.
    pub link: String,
}

/// The signs of the attempts of `params.test_id` asked for.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let mut connection =
        (state.pool.acquire().await).map_err(|e| failed("read a test's attempts", &e))?;
    let title = test_title(&mut connection, params.test_id).await?;
    let wanted = students(&mut connection, &params).await?;
    let mut data = (load_test(&mut connection, params.test_id).await)
        .map_err(|error| failed("read a test's attempts", &*error))?;
    let extra = (load_extra(&mut connection, &data, params.test_id).await)
        .map_err(|error| failed("read a test's answers", &error))?;
    drop(connection);
    let attempts = attempts(&data, &extra, params.test_id, wanted.as_deref());
    if let (Some(student), true) = (params.student_id, attempts.is_empty()) {
        return Err(format!(
            "student {student} has not started test {}: nothing to screen",
            params.test_id
        ));
    }
    let app = app_address(state);
    let mut answer = Answer {
        test_id: params.test_id,
        title,
        screened: attempts.len(),
        peers: peers(&data, params.test_id),
        fence: None,
        flagged: Vec::new(),
        clean: Vec::new(),
    };
    for (attempt, student, username) in attempts {
        data.attempt = attempt;
        let flags = screen(&data, &extra);
        let Some(tier) = flags.iter().map(|flag| flag.tier).max() else {
            answer.clean.push(format!("{username} ({student})"));
            continue;
        };
        answer.flagged.push(Flagged {
            student_id: student,
            link: work_link(&app, params.test_id, student),
            username,
            tier,
            flags,
        });
    }
    answer
        .flagged
        .sort_by_key(|flagged| std::cmp::Reverse(flagged.tier));
    fence_texts(&mut answer)?;
    Ok(Json(answer))
}

/// The students asked for: one, a group's, or every one (none).
async fn students(
    connection: &mut PgConnection,
    params: &Params,
) -> Result<Option<Vec<i64>>, String> {
    if let Some(student) = params.student_id {
        return Ok(Some(vec![student]));
    }
    let Some(group) = params.group_id else {
        return Ok(None);
    };
    let members = sqlx::query_scalar!(
        "SELECT student_id FROM group_members WHERE group_id = $1",
        group
    )
    .fetch_all(connection)
    .await
    .map_err(|error| failed("read a group", &error))?;
    if members.is_empty() {
        return Err(format!(
            "group {group} has no students: `list_students` gives every group with its id"
        ));
    }
    Ok(Some(members))
}

/// The current attempts of test `test` by the students `wanted` (every
/// student when none): attempt, student and username, by username.
fn attempts(
    data: &Data,
    extra: &Extra,
    test: i64,
    wanted: Option<&[i64]>,
) -> Vec<(i64, i64, String)> {
    let mut found: Vec<(i64, i64, String)> = (data.attempts.iter())
        .filter(|(_, attempt)| attempt.test_id == test)
        .filter_map(|(id, _)| {
            let (student, name) = extra.students.get(id)?;
            let asked = wanted.is_none_or(|wanted| wanted.contains(student));
            asked.then(|| (*id, *student, name.clone()))
        })
        .collect();
    found.sort_by(|left, right| left.2.cmp(&right.2));
    found
}

/// How many attempts came from this test and from others.
fn peers(data: &Data, test: i64) -> Peers {
    let same_test = (data.attempts.values())
        .filter(|attempt| attempt.test_id == test)
        .count();
    Peers {
        same_test,
        other_tests: data.attempts.len() - same_test,
    }
}

/// Fences every refused text of the answer, one fence id for all, drawn
/// only when there is a text.
fn fence_texts(answer: &mut Answer) -> Result<(), String> {
    let texts = (answer.flagged.iter_mut())
        .flat_map(|flagged| flagged.flags.iter_mut())
        .flat_map(|flag| flag.texts.iter_mut());
    let mut fence: Option<String> = None;
    for text in texts {
        let id = match &fence {
            Some(id) => id.clone(),
            None => fence.insert(fence_id()?).clone(),
        };
        *text = fenced(&id, text);
    }
    answer.fence = fence;
    Ok(())
}
