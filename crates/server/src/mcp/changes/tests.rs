//! `create_test` and its undo: a test on a published exam made with the
//! teacher's own save (`assignments::create_in`), as Claude Code's
//! account, in the batch's transaction. The undo deletes it while nobody
//! joined it and no lesson room runs on it.

use serde_json::{Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::{
    CreateTest,
    outcome::{Context, Outcome, server},
    roster::{self, chosen_papers, minutes_of, names, paper_names},
};
use crate::{
    assignments::{NewTest, Saved, Window, create_in, readable_name},
    exams::{
        Exam,
        papers::{MAX_MINUTES, Paper},
    },
    mcp::shared::{epoch_ms, failed, local_time, parse_local, rfc3339_utc, test_link},
};

/// Makes `create_test`.
///
/// # Errors
///
/// The message for the model: an empty title, an exam not published,
/// papers it does not have, minutes out of range, a wrong name, no
/// students, a window that is missing, wrong or over, or the server's
/// failure.
pub async fn create(
    connection: &mut PgConnection,
    context: &Context,
    input: &CreateTest,
) -> Result<Outcome, String> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err("`title` is empty: name the test, such as \"A2 Key for group 1\"".into());
    }
    checked_minutes(input.minutes)?;
    let exam = roster::published(connection, input.exam).await?;
    let papers = chosen_papers(&exam, &input.papers)?;
    let students = roster::students(connection, &input.who).await?;
    let window = window_of(input)?;
    let (opens_at, closes_at) = window.map_or((String::new(), String::new()), |(opens, closes)| {
        (rfc3339_utc(opens), rfc3339_utc(closes))
    });
    let student_ids: Vec<i64> = students.iter().map(|(id, _)| *id).collect();
    let test = NewTest {
        teacher: context.assistant,
        title,
        exam_id: exam.id,
        papers: &papers,
        minutes: input.minutes,
        window: window.map(|_| Window {
            opens_at: &opens_at,
            closes_at: &closes_at,
            link_name: input.link_name.as_deref(),
        }),
        student_ids: &student_ids,
    };
    let (id, link) = created(connection, test).await?;
    let what = described(
        (id, title),
        (&exam, &papers, input.minutes),
        window,
        (&students, link.as_deref()),
    );
    let after = json!({ "test": id, "link": link });
    Ok(Outcome::new(
        what,
        Some(test_link(&context.app, id)),
        json!({}),
        after,
    ))
}

/// Creates `test`: its id and its students' link (none on site).
async fn created(
    connection: &mut PgConnection,
    test: NewTest<'_>,
) -> Result<(i64, Option<String>), String> {
    let saved = create_in(connection, test)
        .await
        .map_err(|error| failed("create a test", &*error))?;
    let Saved::Assignment(id) = saved else {
        return Err(format!(
            "the app refused the test ({saved:?}): check its fields"
        ));
    };
    let link = sqlx::query_scalar!("SELECT link FROM assignments WHERE id = $1", id)
        .fetch_one(&mut *connection)
        .await
        .map_err(server("read a new test"))?;
    Ok((id, link))
}

/// What `create_test` made, in words, its times local.
fn described(
    (id, title): (i64, &str),
    (exam, papers, minutes): (&Exam, &[Paper], Option<u16>),
    window: Option<(OffsetDateTime, OffsetDateTime)>,
    (students, link): (&[(i64, String)], Option<&str>),
) -> String {
    let minutes = minutes.unwrap_or_else(|| minutes_of(exam, papers));
    let when = window.map_or_else(
        || "on site, waiting for \"Start now\"".to_owned(),
        |(opens, closes)| {
            format!(
                "open from {} until {}",
                local_time(epoch_ms(opens)),
                local_time(epoch_ms(closes))
            )
        },
    );
    let students_link =
        link.map_or_else(String::new, |link| format!("; the students' link /{link}"));
    format!(
        "test {id} {title:?} on {:?}: {when}, papers {}, {minutes} minutes, for {}{students_link}",
        exam.title,
        paper_names(papers),
        names(students),
    )
}

/// Refuses minutes out of 1 to [`MAX_MINUTES`].
pub fn checked_minutes(minutes: Option<u16>) -> Result<(), String> {
    if minutes.is_some_and(|minutes| minutes == 0 || minutes > MAX_MINUTES) {
        return Err(format!("`minutes` is 1 to {MAX_MINUTES}, or left out"));
    }
    Ok(())
}

/// The window of `input`, `None` on site.
fn window_of(input: &CreateTest) -> Result<Option<(OffsetDateTime, OffsetDateTime)>, String> {
    if input.on_site {
        if input.opens.is_some() || input.closes.is_some() || input.link_name.is_some() {
            return Err(
                "an on-site test has no window: leave out `opens`, `closes` and \
                        `link_name`; it waits for `set_test_times` with `start_now`"
                    .into(),
            );
        }
        return Ok(None);
    }
    if let Some(name) = &input.link_name
        && readable_name(name).is_none()
    {
        return Err(format!(
            "`link_name` {name:?} must be lowercase latin letters and digits joined by dashes, \
             at most 30 characters, such as `a2-0900`"
        ));
    }
    let (Some(opens), Some(closes)) = (&input.opens, &input.closes) else {
        return Err("a test in a window needs `opens` and `closes`".into());
    };
    let (opens, closes) = (parse_local(opens)?, parse_local(closes)?);
    checked_window(opens, closes)?;
    if closes <= OffsetDateTime::now_utc() {
        return Err(format!(
            "the window would close at {}, which is past",
            local_time(epoch_ms(closes))
        ));
    }
    Ok(Some((opens, closes)))
}

/// Refuses a window that closes before it opens or that is over.
///
/// # Errors
///
/// The message for the model, with the times local.
pub fn checked_window(opens: OffsetDateTime, closes: OffsetDateTime) -> Result<(), String> {
    if closes <= opens {
        return Err(format!(
            "the window closes at {}, not after it opens at {}",
            local_time(epoch_ms(closes)),
            local_time(epoch_ms(opens))
        ));
    }
    Ok(())
}

/// Undoes `create_test` journalled with `after`: deletes the test.
///
/// # Errors
///
/// The message for the model: a student joined, a lesson room runs on it,
/// it is gone, or the server's failure.
pub async fn undo(
    connection: &mut PgConnection,
    context: &Context,
    after: &Value,
) -> Result<String, String> {
    let id = after["test"]
        .as_i64()
        .ok_or_else(|| failed("read a journalled test", &"no test id"))?;
    if context.lessons.of_test(id).is_some() {
        return Err(format!(
            "a lesson room runs on test {id}: the teacher ends it first"
        ));
    }
    let joined = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM exam_attempts WHERE assignment_id = $1) AS "joined!""#,
        id
    )
    .fetch_one(&mut *connection)
    .await
    .map_err(server("read a test's attempts"))?;
    if joined {
        return Err(format!(
            "a student joined test {id}, so it stays: their attempt is on it"
        ));
    }
    let deleted = sqlx::query!("DELETE FROM assignments WHERE id = $1", id)
        .execute(&mut *connection)
        .await
        .map_err(server("delete a test"))?;
    if deleted.rows_affected() == 0 {
        return Err(format!("test {id} was deleted already"));
    }
    Ok(format!("test {id} deleted"))
}
