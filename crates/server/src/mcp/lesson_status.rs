//! `lesson_status`: the live lessons open now, as the teacher's screen
//! shows them: who is in the room, the part each student is on, how many
//! questions each answered, time left and flags in a mock exam.

use std::collections::HashMap;

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::{
    inbox::mode_name,
    shared::{ToolResult, failed, wire_name},
    views::{ClaudeFlagView, FlagView, TimeView},
};
use crate::{
    AppState, db,
    integrity::{read::flags_of_test, reviews::current_flags, rules::Flag},
    lessons::{
        messages::{AnswerMode, RoomView, StudentProgress},
        progress::progress,
        room::Room,
    },
};

/// The input of `lesson_status`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// One lesson by id; left out, every open lesson.
    pub lesson_id: Option<i64>,
}

/// The answer of `lesson_status`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The open lessons, newest first.
    pub lessons: Vec<LessonRow>,
}

/// One open lesson.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LessonRow {
    /// The lesson's id.
    pub lesson_id: i64,
    /// The exam it runs.
    pub exam: String,
    /// `together` (one answer per question for the room, no timer) or
    /// `mock_exam` (each student sits an on-site test with its timer).
    pub mode: &'static str,
    /// A mock exam's test, for `test_status` and `pipeline_status`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_id: Option<i64>,
    /// A mock exam's pace: `teacher` (everyone answers in the part shown)
    /// or `student` (each moves freely).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pace: Option<String>,
    /// The teacher stopped the mock exam: everything was handed in.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    /// The part on the teacher's screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_shown: Option<String>,
    /// Questions in the lesson's exam.
    pub questions: usize,
    /// The students of the room, in the room's order.
    pub students: Vec<LessonStudent>,
}

/// One student of a lesson.
#[derive(Debug, Serialize, JsonSchema)]
pub struct LessonStudent {
    /// The student's id.
    pub student_id: i64,
    /// The username.
    pub username: String,
    /// Connected to the room now.
    pub online: bool,
    /// In a mock exam: the part on the student's screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// Questions answered: in a mock exam the student's own, together the
    /// room's answers the student set.
    pub answered: u32,
    /// In a mock exam: where the student's time stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<TimeView>,
    /// In a mock exam: the integrity rules' flags, strongest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<FlagView>,
    /// In a mock exam: the flags of your own integrity review.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub claude_flags: Vec<ClaudeFlagView>,
}

/// The lessons `params` asks for.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let rooms = match params.lesson_id {
        Some(id) => vec![state.lessons.get(id).ok_or_else(|| {
            format!("no lesson {id} is open: `lesson_status` without an id lists the open ones")
        })?],
        None => state.lessons.all(),
    };
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a lesson", &e))?;
    let mut lessons = Vec::with_capacity(rooms.len());
    for room in rooms {
        let row = (lesson_row(&mut connection, &room).await)
            .map_err(|error| failed("read a lesson", &*error))?;
        lessons.push(row);
    }
    Ok(Json(Answer { lessons }))
}

/// The row of `room`.
async fn lesson_row(connection: &mut PgConnection, room: &Room) -> Result<LessonRow, db::Error> {
    let view = room.view(room.teacher.id);
    let sections = &room.exam.sections;
    let mock = room.answer_mode == AnswerMode::Individual;
    let students = match room.assignment_id.filter(|_| mock) {
        Some(test) => mock_students(connection, room, &view, test).await?,
        None => together_students(room, &view),
    };
    let shown = usize::try_from(view.section_index).unwrap_or(usize::MAX);
    Ok(LessonRow {
        lesson_id: room.id,
        exam: room.exam.title.clone(),
        mode: mode_name(room.answer_mode),
        test_id: room.assignment_id,
        pace: mock.then(|| wire_name(&view.pace)),
        stopped: view.stopped,
        part_shown: sections.get(shown).map(|section| section.title.clone()),
        questions: sections.iter().map(|section| section.items.len()).sum(),
        students,
    })
}

/// The title of part `id` of `room`'s exam.
fn title_of(room: &Room, id: i64) -> Option<String> {
    (room.exam.sections.iter())
        .find(|section| section.id == id)
        .map(|section| section.title.clone())
}

/// Whether `user_id` is connected to the room `view` shows.
fn online(view: &RoomView, user_id: i64) -> bool {
    (view.people.iter()).any(|person| person.user_id == user_id && person.online)
}

/// The students of a room answering together: the answers each set.
fn together_students(room: &Room, view: &RoomView) -> Vec<LessonStudent> {
    (room.students.iter())
        .map(|student| LessonStudent {
            student_id: student.id,
            username: student.username.clone(),
            online: online(view, student.id),
            part: None,
            answered: u32::try_from(
                view.answers
                    .iter()
                    .filter(|a| a.user_id == student.id)
                    .count(),
            )
            .unwrap_or(u32::MAX),
            time: None,
            flags: Vec::new(),
            claude_flags: Vec::new(),
        })
        .collect()
}

/// The students of a mock exam on test `test`: their progress and flags.
async fn mock_students(
    connection: &mut PgConnection,
    room: &Room,
    view: &RoomView,
    test: i64,
) -> Result<Vec<LessonStudent>, db::Error> {
    let ids: Vec<i64> = room.students.iter().map(|student| student.id).collect();
    let (rows, _) = progress(connection, test, &ids).await?;
    let attempts = attempts_of(connection, test).await?;
    let mut flags: HashMap<i64, Vec<Flag>> = flags_of_test(connection, test).await?;
    let mut claude = current_flags(connection, None, Some(test)).await?;
    let progress: HashMap<i64, StudentProgress> =
        rows.into_iter().map(|row| (row.user_id, row)).collect();
    Ok((room.students.iter())
        .map(|student| {
            let row = progress.get(&student.id);
            let attempt = attempts.get(&student.id);
            LessonStudent {
                student_id: student.id,
                username: student.username.clone(),
                online: online(view, student.id),
                part: row
                    .and_then(|row| row.section_id)
                    .and_then(|id| title_of(room, id)),
                answered: row.map_or(0, |row| row.answered.iter().map(|part| part.count).sum()),
                time: Some(TimeView::of(row.and_then(|row| row.time.as_ref()))),
                flags: FlagView::all(
                    &attempt
                        .and_then(|attempt| flags.remove(attempt))
                        .unwrap_or_default(),
                ),
                claude_flags: ClaudeFlagView::all(
                    &attempt
                        .and_then(|attempt| claude.remove(attempt))
                        .unwrap_or_default(),
                ),
            }
        })
        .collect())
}

/// The attempt of each student of test `test`, by student.
async fn attempts_of(
    connection: &mut PgConnection,
    test: i64,
) -> Result<HashMap<i64, i64>, sqlx::Error> {
    let rows = sqlx::query!(
        "SELECT student_id, id FROM exam_attempts WHERE assignment_id = $1 AND replaced_at IS NULL",
        test
    )
    .fetch_all(connection)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.student_id, row.id))
        .collect())
}
