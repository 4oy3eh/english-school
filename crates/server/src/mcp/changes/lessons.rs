//! `open_lesson`: a lesson room on a published exam, as the teacher's
//! "Open lesson" (`POST /api/lessons`) makes it. A mock exam's on-site test
//! is made in the batch's transaction (`assignments::create_in`); the room
//! itself lives in the app's memory, so it opens only once the batch is
//! committed (`AfterCommit::OpenRoom`): a batch only checked opens nothing.
//!
//! The room is run by a teacher account, never Claude Code's: only its
//! teacher controls and ends it. It is never undone: room ids start again
//! after a restart, so an undo could close another lesson; the teacher
//! ends the room in the app.

use serde_json::json;
use sqlx::PgConnection;

use super::{
    LessonControl, LessonMode, LessonPace, OpenLesson,
    outcome::{AfterCommit, Context, Outcome, server},
    roster::{self, chosen_papers, minutes_of, names, paper_names},
    tests::checked_minutes,
};
use crate::{
    assignments::{NewTest, Saved, create_in},
    exams::Exam,
    lessons::{
        messages::{AnswerMode, Control, Pace},
        room::{Member, RoomSetup},
    },
    mcp::shared::{failed, test_link},
};

/// Makes `open_lesson`.
///
/// # Errors
///
/// The message for the model: an exam not published, papers it does not
/// have, minutes out of range, a wrong name, no students, no such teacher,
/// or the server's failure.
pub async fn open(
    connection: &mut PgConnection,
    context: &Context,
    input: &OpenLesson,
) -> Result<Outcome, String> {
    checked_fields(input)?;
    let mut exam = roster::published(connection, input.exam).await?;
    let students = roster::students(connection, &input.who).await?;
    let teacher = teacher(connection, input.teacher.as_deref()).await?;
    let (assignment_id, how) = match input.mode {
        LessonMode::Together => (None, "answered together, no timer".to_owned()),
        LessonMode::MockExam => {
            let (id, how) = mock_exam(connection, context, input, &mut exam, &students).await?;
            (Some(id), how)
        }
    };
    let what = format!(
        "a lesson on {:?} for {}, {how}, run by {}; the room opens once applied",
        exam.title,
        names(&students),
        teacher.username
    );
    let after = json!({ "exam": exam.id, "test": assignment_id, "teacher": teacher.username });
    let setup = RoomSetup {
        teacher,
        students: (students.into_iter())
            .map(|(id, username)| Member { id, username })
            .collect(),
        exam,
        control: match input.control {
            Some(LessonControl::Everyone) => Control::Everyone,
            Some(LessonControl::Teacher) | None => Control::Teacher,
        },
        answer_mode: match input.mode {
            LessonMode::Together => AnswerMode::Shared,
            LessonMode::MockExam => AnswerMode::Individual,
        },
        assignment_id,
        pace: match (input.mode, input.pace) {
            (LessonMode::MockExam, Some(LessonPace::Teacher)) => Pace::Teacher,
            _ => Pace::Student,
        },
        stopped: false,
    };
    let link = assignment_id.map(|id| test_link(&context.app, id));
    let mut outcome = Outcome::new(what, link, json!({}), after);
    outcome.undoable = false;
    outcome.after_commit = Some(AfterCommit::OpenRoom(Box::new(setup)));
    Ok(outcome)
}

/// Refuses the fields of a mock exam in a lesson answered together, and
/// the control of a mock exam.
fn checked_fields(input: &OpenLesson) -> Result<(), String> {
    match input.mode {
        LessonMode::Together
            if !input.papers.is_empty() || input.minutes.is_some() || input.pace.is_some() =>
        {
            Err("a lesson answered together has no papers, minutes or pace: leave them out".into())
        }
        LessonMode::MockExam if input.control.is_some() => Err(
            "a mock exam has no `control`: the teacher controls it; `pace` says who moves through \
             the parts"
                .into(),
        ),
        _ => checked_minutes(input.minutes),
    }
}

/// Makes the on-site test of a mock exam and keeps the sections of its
/// papers in `exam`: the test's id and how the lesson runs, in words.
async fn mock_exam(
    connection: &mut PgConnection,
    context: &Context,
    input: &OpenLesson,
    exam: &mut Exam,
    students: &[(i64, String)],
) -> Result<(i64, String), String> {
    let papers = chosen_papers(exam, &input.papers)?;
    let student_ids: Vec<i64> = students.iter().map(|(id, _)| *id).collect();
    let test = NewTest {
        teacher: context.assistant,
        title: &exam.title,
        exam_id: exam.id,
        papers: &papers,
        minutes: input.minutes,
        window: None,
        student_ids: &student_ids,
    };
    let saved = create_in(connection, test)
        .await
        .map_err(|error| failed("create a mock exam's test", &*error))?;
    let Saved::Assignment(id) = saved else {
        return Err(format!("the app refused the mock exam's test ({saved:?})"));
    };
    let minutes = input.minutes.unwrap_or_else(|| minutes_of(exam, &papers));
    exam.sections
        .retain(|section| papers.contains(&section.paper));
    let how = format!(
        "a mock exam of {} in {minutes} minutes (on-site test {id}, waiting for \"Start now\")",
        paper_names(&papers)
    );
    Ok((id, how))
}

/// The teacher account named `username`, or the only one when none is
/// named.
async fn teacher(connection: &mut PgConnection, username: Option<&str>) -> Result<Member, String> {
    let teachers = sqlx::query_as!(
        Member,
        "SELECT id, username FROM users WHERE role = 'teacher' ORDER BY lower(username)"
    )
    .fetch_all(connection)
    .await
    .map_err(server("read the teachers"))?;
    let list = || {
        (teachers.iter())
            .map(|teacher| teacher.username.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let found = match username.map(str::trim) {
        Some(name) => (teachers.iter()).find(|teacher| teacher.username.eq_ignore_ascii_case(name)),
        None if teachers.len() == 1 => teachers.first(),
        None => None,
    };
    found.cloned().ok_or_else(|| match username {
        Some(name) => format!("no teacher is named {name:?}; the teachers: {}", list()),
        None => format!(
            "name the teacher who runs the lesson in `teacher`; the teachers: {}",
            list()
        ),
    })
}
