//! Creating, changing and deleting a test. A test is saved whole: its
//! title, exam, papers, minutes, kind with its window or start, and
//! students with their extra minutes. Once a student started, the exam,
//! the papers and the kind stay, that student stays with their extra
//! minutes, and the test is not deleted: the attempt is on them. An on-site
//! test also keeps its start and minutes, so everyone ends together.
//!
//! A test in a window gets its link (`super::link`) when it is saved first,
//! or becomes one; a new readable name gives it a new link. Turning it into
//! an on-site test takes the link away.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, TestKind, internal_error,
    link::{give_link, level_name, readable_name},
    published_exams, read_papers,
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db,
    exams::{
        content::to_text,
        papers::{MAX_MINUTES, Paper},
    },
    login,
};

/// The routes that change tests, with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_assignment))
        .routes(routes!(update_assignment, delete_assignment))
}

/// A test as the teacher saves it: every field at once.
#[derive(Deserialize, ToSchema)]
struct AssignmentInput {
    /// Title, not empty, such as "A2 Key for group 1".
    title: String,
    /// The exam; it must be published.
    exam_id: i64,
    /// The papers sat: at least one, each a paper of the exam's published
    /// version.
    papers: Vec<Paper>,
    /// The whole test's minutes, 1 to 600; `null` for the exam's minutes of
    /// the papers.
    minutes: Option<u16>,
    /// In a window (when left out) or on site.
    #[serde(default)]
    kind: TestKind,
    /// In a window: students join from this time, RFC 3339, such as
    /// `2026-12-22T09:00:00Z`. `null` on site.
    #[schema(format = DateTime)]
    opens_at: Option<String>,
    /// In a window: until before this time, after `opens_at`. `null` on
    /// site.
    #[schema(format = DateTime)]
    closes_at: Option<String>,
    /// On site: when everyone's time starts; `null` until the teacher's
    /// "Start now". Always `null` in a window.
    #[schema(format = DateTime)]
    starts_at: Option<String>,
    /// The students, each once.
    students: Vec<StudentInput>,
    /// In a window: the readable part of the students' link, lowercase
    /// latin letters and digits joined by dashes, at most 30 characters,
    /// such as `a2-0900`; empty for the exam's level (`a2`). Left out: the
    /// exam's level on a new test, the name kept on a change. A different
    /// name gives the test a new link with new words.
    #[serde(default)]
    link_name: Option<String>,
}

/// A student of a test as it is saved.
#[derive(Deserialize, ToSchema)]
struct StudentInput {
    /// The student's id.
    student_id: i64,
    /// Minutes on top of the test's, 0 to 600.
    extra_minutes: u16,
}

/// Id of a created test.
#[derive(Serialize, ToSchema)]
struct Created {
    /// The new test's id.
    id: i64,
    /// In a window: its link's path without the leading slash, such as
    /// `winter-2026/a2-0900-green-apple`; `null` on site.
    link: Option<String>,
}

/// What saving a test came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    /// Saved; the test's id.
    Assignment(i64),
    /// No test has the id.
    NotFound,
    /// A field is wrong (`422`): nothing was written.
    Invalid,
    /// A student started, and the change would take the attempt's exam,
    /// papers or student away, change the kind, change that student's
    /// extra minutes, or change an on-site test's start or minutes
    /// (`409`).
    Joined,
}

/// Creates a test.
#[utoipa::path(
    post,
    path = "/api/assignments",
    tag = TAG,
    request_body = AssignmentInput,
    responses(
        (status = CREATED, description = "The test is created", body = Created),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = UNPROCESSABLE_ENTITY, description = "Empty title, an exam that is not published, papers it does not have, minutes out of range, a window missing or closing before it opens, a window or start that does not fit the kind, an id that is not a student, or a link name that is not one"),
    ),
)]
async fn create_assignment(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(input): Json<AssignmentInput>,
) -> Result<(StatusCode, Json<Created>), StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let id = answer(save(&state.pool, Target::New(teacher.id), &input).await)?;
    let link = sqlx::query_scalar!("SELECT link FROM assignments WHERE id = $1", id)
        .fetch_one(&state.pool)
        .await
        .map_err(|error| internal_error("read a new test's link", &error))?;
    tracing::info!(assignment = id, teacher = teacher.id, link, "test created");
    Ok((StatusCode::CREATED, Json(Created { id, link })))
}

/// Changes a test. Once a student started, its exam, papers and kind stay,
/// and that student stays with their extra minutes; the title, minutes
/// (for students who have not started), window, other students and their
/// extra minutes still change. An on-site test's start and minutes stay
/// too, so everyone ends together.
#[utoipa::path(
    put,
    path = "/api/assignments/{id}",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    request_body = AssignmentInput,
    responses(
        (status = NO_CONTENT, description = "The test is saved"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such test"),
        (status = CONFLICT, description = "A student started: the exam, the papers, the kind, that student or their extra minutes would change, or an on-site test's start or minutes"),
        (status = UNPROCESSABLE_ENTITY, description = "A field is wrong, as for a new test"),
    ),
)]
async fn update_assignment(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<AssignmentInput>,
) -> Result<StatusCode, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    answer(save(&state.pool, Target::Existing(id), &input).await)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes a test no student joined.
#[utoipa::path(
    delete,
    path = "/api/assignments/{id}",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    responses(
        (status = NO_CONTENT, description = "The test is deleted"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such test"),
        (status = CONFLICT, description = "A student joined it"),
    ),
)]
async fn delete_assignment(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    // An attempt refers to its student of the test, so the delete fails on
    // the foreign key instead of taking the attempt with it.
    let deleted = sqlx::query!("DELETE FROM assignments WHERE id = $1", id)
        .execute(&state.pool)
        .await;
    match deleted {
        Ok(done) if done.rows_affected() == 0 => Err(StatusCode::NOT_FOUND),
        Ok(_) => {
            tracing::info!(assignment = id, teacher = teacher.id, "test deleted");
            Ok(StatusCode::NO_CONTENT)
        }
        Err(sqlx::Error::Database(error)) if error.is_foreign_key_violation() => {
            Err(StatusCode::CONFLICT)
        }
        Err(error) => Err(internal_error("delete a test", &error)),
    }
}

/// A new test made outside the Tests screen: the on-site test of a
/// lesson's mock exam (step 5.1b), or a test Claude Code makes (`mcp`).
#[derive(Debug, Clone, Copy)]
pub struct NewTest<'fields> {
    /// Who makes it: the teacher, or Claude Code's account.
    pub teacher: i64,
    /// The test's title.
    pub title: &'fields str,
    /// A published exam.
    pub exam_id: i64,
    /// The papers sat.
    pub papers: &'fields [Paper],
    /// The minutes; `None` for the exam's minutes of the papers.
    pub minutes: Option<u16>,
    /// In a window: its times and link name; `None` on site, waiting for
    /// "Start now".
    pub window: Option<Window<'fields>>,
    /// The students, without extra minutes.
    pub student_ids: &'fields [i64],
}

/// The window of a new test.
#[derive(Debug, Clone, Copy)]
pub struct Window<'fields> {
    /// Students join from this time, RFC 3339.
    pub opens_at: &'fields str,
    /// Until before this time, RFC 3339.
    pub closes_at: &'fields str,
    /// The readable part of the link; `None` for the exam's level.
    pub link_name: Option<&'fields str>,
}

/// Creates the on-site test of a mock exam, waiting for "Start now"; its
/// id, or `None` when a field is wrong as for a `422` of the test routes.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn create_on_site(pool: &PgPool, test: NewTest<'_>) -> Result<Option<i64>, db::Error> {
    let mut transaction = pool.begin().await?;
    let Saved::Assignment(id) = create_in(&mut transaction, test).await? else {
        return Ok(None);
    };
    transaction.commit().await?;
    tracing::info!(
        assignment = id,
        teacher = test.teacher,
        "lesson test created"
    );
    Ok(Some(id))
}

/// Creates `test` in the caller's transaction, checked as the test routes
/// check it; the caller rolls back when it is not `Saved::Assignment`.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn create_in(
    connection: &mut PgConnection,
    test: NewTest<'_>,
) -> Result<Saved, db::Error> {
    let input = AssignmentInput {
        title: test.title.to_owned(),
        exam_id: test.exam_id,
        papers: test.papers.to_vec(),
        minutes: test.minutes,
        kind: if test.window.is_some() {
            TestKind::Window
        } else {
            TestKind::OnSite
        },
        opens_at: test.window.map(|window| window.opens_at.to_owned()),
        closes_at: test.window.map(|window| window.closes_at.to_owned()),
        starts_at: None,
        link_name: test
            .window
            .and_then(|window| window.link_name.map(str::to_owned)),
        students: (test.student_ids.iter())
            .map(|&student_id| StudentInput {
                student_id,
                extra_minutes: 0,
            })
            .collect(),
    };
    save_in(connection, Target::New(test.teacher), &input).await
}

/// Sets the window of test `id` in the caller's transaction, every other
/// field as it is, as the teacher's "Save" with new times; `Invalid` for
/// an on-site test or times the routes refuse.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn set_window_in(
    connection: &mut PgConnection,
    id: i64,
    opens_at: &str,
    closes_at: &str,
) -> Result<Saved, db::Error> {
    let Some(test) = sqlx::query!(
        "SELECT title, exam_id, papers, minutes, kind FROM assignments WHERE id = $1 FOR UPDATE",
        id
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(Saved::NotFound);
    };
    if test.kind != "window" {
        return Ok(Saved::Invalid);
    }
    let students = sqlx::query!(
        "SELECT student_id, extra_minutes FROM assignment_students WHERE assignment_id = $1",
        id
    )
    .fetch_all(&mut *connection)
    .await?;
    let input = AssignmentInput {
        title: test.title,
        exam_id: test.exam_id,
        papers: read_papers(&test.papers)?,
        minutes: test.minutes.and_then(|minutes| u16::try_from(minutes).ok()),
        kind: TestKind::Window,
        opens_at: Some(opens_at.to_owned()),
        closes_at: Some(closes_at.to_owned()),
        starts_at: None,
        link_name: None,
        students: (students.into_iter())
            .map(|student| StudentInput {
                student_id: student.student_id,
                extra_minutes: u16::try_from(student.extra_minutes).unwrap_or_default(),
            })
            .collect(),
    };
    save_in(connection, Target::Existing(id), &input).await
}

/// The status of a save that did not succeed, or the test's id.
fn answer(saved: Result<Saved, db::Error>) -> Result<i64, StatusCode> {
    match saved {
        Ok(Saved::Assignment(id)) => Ok(id),
        Ok(Saved::NotFound) => Err(StatusCode::NOT_FOUND),
        Ok(Saved::Invalid) => Err(StatusCode::UNPROCESSABLE_ENTITY),
        Ok(Saved::Joined) => Err(StatusCode::CONFLICT),
        Err(error) => Err(internal_error("save a test", &*error)),
    }
}

/// The test a save writes.
#[derive(Clone, Copy)]
enum Target {
    /// A new one, made by the teacher with this id.
    New(i64),
    /// The test with this id.
    Existing(i64),
}

/// A test's fields checked and in the shape they are stored in.
struct Row<'input> {
    /// The trimmed title.
    title: &'input str,
    /// The kind's serde name.
    kind: String,
    /// The papers' serde names, in Cambridge order, each once.
    papers: Vec<String>,
    /// The minutes, when set.
    minutes: Option<i16>,
    /// The students' ids.
    student_ids: Vec<i64>,
    /// Their extra minutes, in the same order.
    extra_minutes: Vec<i16>,
    /// The readable name of the link when one was sent, lower case; empty
    /// for the exam's level.
    link_name: Option<String>,
}

/// Saves the test in one transaction; nothing is written unless all of it
/// is.
async fn save(pool: &PgPool, target: Target, input: &AssignmentInput) -> Result<Saved, db::Error> {
    let mut transaction = pool.begin().await?;
    let saved = save_in(&mut transaction, target, input).await?;
    // Dropping the transaction rolls a refused save back.
    if matches!(saved, Saved::Assignment(_)) {
        transaction.commit().await?;
    }
    Ok(saved)
}

/// Saves the test in the caller's transaction. Anything but
/// `Saved::Assignment` may leave part of it written, or the transaction
/// aborted: the caller rolls back then.
async fn save_in(
    transaction: &mut PgConnection,
    target: Target,
    input: &AssignmentInput,
) -> Result<Saved, db::Error> {
    let Some(row) = checked(input)? else {
        return Ok(Saved::Invalid);
    };
    let exam = published_exams(&mut *transaction, Some(input.exam_id)).await?;
    let Some(exam) = exam.first() else {
        return Ok(Saved::Invalid);
    };
    if !input.papers.iter().all(|paper| exam.papers.contains(paper)) {
        return Ok(Saved::Invalid);
    }
    let level = level_name(exam.level);
    let written = match target {
        Target::New(teacher) => insert(transaction, teacher, input, &row).await,
        Target::Existing(id) => update(transaction, id, input, &row).await,
    };
    let id = match written {
        Ok(Saved::Assignment(id)) => id,
        Ok(other) => return Ok(other),
        Err(error) => return refused(error),
    };
    match set_students(transaction, id, &row).await {
        Ok(None) => {}
        Ok(Some(refusal)) => return Ok(refusal),
        Err(error) => return refused(error),
    }
    if input.kind == TestKind::Window {
        let wanted = row
            .link_name
            .as_deref()
            .map(|name| if name.is_empty() { level } else { name });
        keep_link(transaction, id, wanted.unwrap_or(level), wanted.is_some()).await?;
    }
    Ok(Saved::Assignment(id))
}

/// Whether the window and the start fit the kind: a window test has both
/// ends of its window and no start, an on-site test no window.
const fn fits_kind(input: &AssignmentInput) -> bool {
    match input.kind {
        TestKind::Window => {
            input.opens_at.is_some() && input.closes_at.is_some() && input.starts_at.is_none()
        }
        TestKind::OnSite => input.opens_at.is_none() && input.closes_at.is_none(),
    }
}

/// The fields of `input` as they are stored; `None` for an empty title,
/// no papers, minutes out of range, a window or start that does not fit
/// the kind, or a student listed twice.
fn checked(input: &AssignmentInput) -> Result<Option<Row<'_>>, serde_json::Error> {
    let title = input.title.trim();
    let in_range = |minutes: u16| minutes <= MAX_MINUTES;
    let mut student_ids: Vec<i64> = input.students.iter().map(|s| s.student_id).collect();
    student_ids.sort_unstable();
    student_ids.dedup();
    let link_name = match input.link_name.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(String::new()),
        Some(text) => match readable_name(text) {
            Some(name) => Some(name),
            None => return Ok(None),
        },
    };
    if title.is_empty()
        || !fits_kind(input)
        || input.papers.is_empty()
        || input
            .minutes
            .is_some_and(|minutes| minutes == 0 || !in_range(minutes))
        || !input.students.iter().all(|s| in_range(s.extra_minutes))
        || student_ids.len() != input.students.len()
    {
        return Ok(None);
    }
    let mut papers = input.papers.clone();
    papers.sort_unstable();
    papers.dedup();
    Ok(Some(Row {
        title,
        kind: to_text(&input.kind)?,
        papers: papers.iter().map(to_text).collect::<Result<_, _>>()?,
        minutes: input
            .minutes
            .and_then(|minutes| i16::try_from(minutes).ok()),
        student_ids: input.students.iter().map(|s| s.student_id).collect(),
        extra_minutes: (input.students.iter())
            .map(|s| i16::try_from(s.extra_minutes).unwrap_or(i16::MAX))
            .collect(),
        link_name,
    }))
}

/// What a refused statement means: a wrong value (a time that is not one,
/// a window closing before it opens) is `Invalid`, taking a joined student
/// away is `Joined`; anything else is an error.
fn refused(error: sqlx::Error) -> Result<Saved, db::Error> {
    if let sqlx::Error::Database(database) = &error {
        // Class 22 is a data exception, such as a malformed time.
        let data_exception = database.code().is_some_and(|code| code.starts_with("22"));
        if data_exception || database.is_check_violation() {
            return Ok(Saved::Invalid);
        }
        if database.is_foreign_key_violation() {
            return Ok(Saved::Joined);
        }
    }
    Err(error.into())
}

/// Inserts a new test without its students.
async fn insert(
    transaction: &mut PgConnection,
    teacher: i64,
    input: &AssignmentInput,
    row: &Row<'_>,
) -> Result<Saved, sqlx::Error> {
    sqlx::query_scalar!(
        "INSERT INTO assignments
             (title, exam_id, papers, minutes, kind, opens_at, closes_at, starts_at, created_by)
         VALUES ($1, $2, $3, $4, $5, $6::text::timestamptz, $7::text::timestamptz,
                 $8::text::timestamptz, $9)
         RETURNING id",
        row.title,
        input.exam_id,
        &row.papers,
        row.minutes,
        row.kind,
        input.opens_at,
        input.closes_at,
        input.starts_at,
        teacher
    )
    .fetch_one(&mut *transaction)
    .await
    .map(Saved::Assignment)
}

/// Changes test `id` without its students; the exam, the papers and the
/// kind only while no student joined, nor an on-site test's start and
/// minutes. An on-site test loses its link.
async fn update(
    transaction: &mut PgConnection,
    id: i64,
    input: &AssignmentInput,
    row: &Row<'_>,
) -> Result<Saved, sqlx::Error> {
    let current = sqlx::query!(
        r#"SELECT exam_id, papers, kind, minutes,
                  date_trunc('second', starts_at)
                      IS NOT DISTINCT FROM date_trunc('second', $2::text::timestamptz)
                      AS "same_start!",
                  EXISTS (SELECT 1 FROM exam_attempts WHERE assignment_id = $1) AS "joined!"
           FROM assignments WHERE id = $1 FOR UPDATE"#,
        id,
        input.starts_at
    )
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(current) = current else {
        return Ok(Saved::NotFound);
    };
    let on_site_changed =
        current.kind == "on_site" && (!current.same_start || current.minutes != row.minutes);
    let sat_changed = current.exam_id != input.exam_id
        || current.papers != row.papers
        || current.kind != row.kind
        || on_site_changed;
    if current.joined && sat_changed {
        return Ok(Saved::Joined);
    }
    sqlx::query!(
        "UPDATE assignments
         SET title = $2, exam_id = $3, papers = $4, minutes = $5, kind = $6,
             opens_at = $7::text::timestamptz, closes_at = $8::text::timestamptz,
             starts_at = $9::text::timestamptz,
             link = CASE WHEN $6 = 'window' THEN link END,
             link_name = CASE WHEN $6 = 'window' THEN link_name END
         WHERE id = $1",
        id,
        row.title,
        input.exam_id,
        &row.papers,
        row.minutes,
        row.kind,
        input.opens_at,
        input.closes_at,
        input.starts_at
    )
    .execute(&mut *transaction)
    .await?;
    Ok(Saved::Assignment(id))
}

/// Makes the row's students those of test `id`, with their extra minutes;
/// `Invalid` when an id is not a student, `Joined` when the extra minutes
/// of a student who started would change (the teacher gives time instead).
/// Removing a student who started fails on the attempt's foreign key.
async fn set_students(
    transaction: &mut PgConnection,
    id: i64,
    row: &Row<'_>,
) -> Result<Option<Saved>, sqlx::Error> {
    let students = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM users WHERE id = ANY($1) AND role = 'student'"#,
        &row.student_ids
    )
    .fetch_one(&mut *transaction)
    .await?;
    if usize::try_from(students).ok() != Some(row.student_ids.len()) {
        return Ok(Some(Saved::Invalid));
    }
    let started_changed = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM assignment_students s
               JOIN exam_attempts t
                   ON t.assignment_id = s.assignment_id AND t.student_id = s.student_id
                       AND t.replaced_at IS NULL
               JOIN UNNEST($2::bigint[], $3::smallint[]) AS given (student_id, extra_minutes)
                   ON given.student_id = s.student_id
               WHERE s.assignment_id = $1 AND given.extra_minutes <> s.extra_minutes
           ) AS "changed!""#,
        id,
        &row.student_ids,
        &row.extra_minutes
    )
    .fetch_one(&mut *transaction)
    .await?;
    if started_changed {
        return Ok(Some(Saved::Joined));
    }
    sqlx::query!(
        "DELETE FROM assignment_students WHERE assignment_id = $1 AND student_id <> ALL($2)",
        id,
        &row.student_ids
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query!(
        "INSERT INTO assignment_students (assignment_id, student_id, extra_minutes)
         SELECT $1, student_id, extra_minutes FROM UNNEST($2::bigint[], $3::smallint[])
             AS given (student_id, extra_minutes)
         ON CONFLICT (assignment_id, student_id)
         DO UPDATE SET extra_minutes = EXCLUDED.extra_minutes",
        id,
        &row.student_ids,
        &row.extra_minutes
    )
    .execute(&mut *transaction)
    .await?;
    Ok(None)
}

/// Gives test `id`, in a window, a link named `name` when it has none, or
/// when `renamed` and its name is another: a new name draws new words.
async fn keep_link(
    transaction: &mut PgConnection,
    id: i64,
    name: &str,
    renamed: bool,
) -> Result<(), db::Error> {
    let current = sqlx::query_scalar!("SELECT link_name FROM assignments WHERE id = $1", id)
        .fetch_one(&mut *transaction)
        .await?;
    let stays = current
        .as_deref()
        .is_some_and(|current| !renamed || current == name);
    if !stays {
        let link = give_link(transaction, id, name).await?;
        tracing::info!(assignment = id, link, "test link made");
    }
    Ok(())
}
