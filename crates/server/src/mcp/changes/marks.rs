//! `set_mark` and `clear_mark`, and their undo: the teacher's mark change
//! (`results::change`), made as Claude Code's account. The value kept for
//! the undo is the hand mark (a teacher's or Claude's), or none.

use serde_json::{Value, json};
use sqlx::PgConnection;

use super::{
    Change, ClearMark, SetMark, WorkOf,
    outcome::{Context, Outcome, checked_name, journalled_attempt, server},
};
use crate::{
    mcp::shared::work_link,
    results::{
        change::{Change as MarkChange, Refusal, Target, change_in},
        work::attempt_of,
    },
};

/// The item a mark change is for.
#[derive(Debug, Clone, Copy)]
struct Item<'a> {
    /// Whose work.
    work: &'a WorkOf,
    /// The item.
    id: i64,
    /// The subscale of a Writing task, when one.
    subscale: Option<&'a str>,
}

/// Makes `set_mark`.
///
/// # Errors
///
/// The message for the model: a wrong name, a mark that does not apply,
/// or the server's failure.
pub async fn set(
    connection: &mut PgConnection,
    context: &Context,
    input: &SetMark,
) -> Result<Outcome, String> {
    let item = Item {
        work: &input.work,
        id: input.item,
        subscale: input.subscale.as_deref(),
    };
    let change = match item.subscale {
        None => MarkChange::Set(input.marks),
        Some(criterion) => MarkChange::Subscale {
            criterion: criterion.to_owned(),
            mark: Some(whole(input.marks)?),
        },
    };
    marked(connection, context, item, &change).await
}

/// Makes `clear_mark`.
///
/// # Errors
///
/// The message for the model: a wrong name, an item the key does not
/// mark, or the server's failure.
pub async fn clear(
    connection: &mut PgConnection,
    context: &Context,
    input: &ClearMark,
) -> Result<Outcome, String> {
    let item = Item {
        work: &input.work,
        id: input.item,
        subscale: input.subscale.as_deref(),
    };
    let change = match item.subscale {
        None => MarkChange::Clear,
        Some(criterion) => MarkChange::Subscale {
            criterion: criterion.to_owned(),
            mark: None,
        },
    };
    marked(connection, context, item, &change).await
}

/// `marks` as a subscale's whole mark.
fn whole(marks: f64) -> Result<u8, String> {
    (0..=u8::MAX)
        .find(|mark| (f64::from(*mark) - marks).abs() < f64::EPSILON)
        .ok_or_else(|| format!("a subscale's mark is a whole number from 0, not {marks}"))
}

/// Makes `change` of `item` after checking the student's name: before
/// and after are the hand mark and the marks that count.
async fn marked(
    connection: &mut PgConnection,
    context: &Context,
    item: Item<'_>,
    change: &MarkChange,
) -> Result<Outcome, String> {
    let name = checked_name(connection, &item.work.who).await?;
    let attempt = started(connection, item.work).await?;
    let before = state(connection, attempt, item).await?;
    changed(connection, context, item, change).await?;
    let mut after = state(connection, attempt, item).await?;
    let what = format!(
        "{name}: item {}{}, {} → {} marks",
        item.id,
        item.subscale
            .map_or_else(String::new, |criterion| format!(" ({criterion})")),
        shown(&before),
        shown(&after)
    );
    let link = work_link(&context.app, item.work.test, item.work.who.student);
    // The undo checks the attempt is still this one (a reset since).
    after["attempt"] = attempt.into();
    Ok(Outcome::new(what, Some(link), before, after))
}

/// Makes `change` of `item` as Claude Code's account.
async fn changed(
    connection: &mut PgConnection,
    context: &Context,
    item: Item<'_>,
    change: &MarkChange,
) -> Result<(), String> {
    let target = Target {
        id: item.work.test,
        student_id: item.work.who.student,
        item_id: item.id,
        teacher: context.assistant,
    };
    let applied = change_in(connection, target, change)
        .await
        .map_err(server("change a mark"))?;
    applied
        .map(drop)
        .map_err(|refusal| refused(refusal, change))
}

/// What `refusal` of `change` means for the model.
fn refused(refusal: Refusal, change: &MarkChange) -> String {
    match refusal {
        Refusal::NotFound => "the student has not started this test, or the item is not in \
                              the papers sat: `student_work` lists the items"
            .to_owned(),
        Refusal::NotMarked => "the work is not marked now: the student answers again or its \
                               marks are coming; try later"
            .to_owned(),
        Refusal::Invalid => match change {
            MarkChange::Set(_) => "marks out of 0 to the item's maximum, or a Writing task \
                                   marked by subscales: give `subscale`"
                .to_owned(),
            MarkChange::Clear => "the key does not mark this item: set a mark instead".to_owned(),
            _ => "not a Writing task marked by subscales, no such subscale, or a mark over its \
                  top"
            .to_owned(),
        },
    }
}

/// The attempt of the work's student.
async fn started(connection: &mut PgConnection, work: &WorkOf) -> Result<i64, String> {
    attempt_of(connection, work.test, work.who.student)
        .await
        .map_err(server("read an attempt"))?
        .ok_or_else(|| "the student has not started this test".to_owned())
}

/// The hand mark of `item` and, without a subscale, the marks that count.
async fn state(
    connection: &mut PgConnection,
    attempt: i64,
    item: Item<'_>,
) -> Result<Value, String> {
    let Some(criterion) = item.subscale else {
        let row = sqlx::query!(
            "SELECT m.awarded, o.awarded AS \"hand_mark?\" FROM attempt_marks m
             LEFT JOIN mark_overrides o ON o.attempt_id = m.attempt_id AND o.item_id = m.item_id
             WHERE m.attempt_id = $1 AND m.item_id = $2",
            attempt,
            item.id
        )
        .fetch_optional(connection)
        .await
        .map_err(server("read a mark"))?;
        let (awarded, hand) = row.map_or((None, None), |row| (row.awarded, row.hand_mark));
        return Ok(json!({ "hand_mark": hand, "awarded": awarded }));
    };
    let hand = sqlx::query_scalar!(
        "SELECT mark FROM criterion_overrides
         WHERE attempt_id = $1 AND item_id = $2 AND criterion = $3",
        attempt,
        item.id,
        criterion
    )
    .fetch_optional(connection)
    .await
    .map_err(server("read a subscale's mark"))?;
    Ok(json!({ "subscale": criterion, "hand_mark": hand }))
}

/// The marks that count in `state`, else its hand mark, else "none".
fn shown(state: &Value) -> String {
    let value = if state["awarded"].is_null() {
        &state["hand_mark"]
    } else {
        &state["awarded"]
    };
    value
        .as_f64()
        .map_or_else(|| "none".to_owned(), |marks| marks.to_string())
}

/// Puts the hand mark of `set_mark` or `clear_mark` `change` back to
/// `before`, while it is still `after`; what it did.
///
/// # Errors
///
/// The message for the model: changed since, or the server's failure.
pub async fn undo(
    connection: &mut PgConnection,
    context: &Context,
    change: &Change,
    before: &Value,
    after: &Value,
) -> Result<String, String> {
    let item = match change {
        Change::SetMark(input) => item_of(&input.work, input.item, input.subscale.as_deref()),
        Change::ClearMark(input) => item_of(&input.work, input.item, input.subscale.as_deref()),
        _ => return Err("not a mark change".to_owned()),
    };
    let attempt = journalled_attempt(connection, item.work, after).await?;
    let now = state(connection, attempt, item).await?;
    if now["hand_mark"].as_f64() != after["hand_mark"].as_f64() {
        return Err(format!(
            "the mark was changed since: the hand mark is {} now",
            now["hand_mark"]
        ));
    }
    let back = before["hand_mark"].as_f64();
    let restore = match (item.subscale, back) {
        (None, Some(marks)) => MarkChange::Set(marks),
        (None, None) => MarkChange::Unset,
        (Some(criterion), marks) => MarkChange::Subscale {
            criterion: criterion.to_owned(),
            mark: marks.map(whole).transpose()?,
        },
    };
    changed(connection, context, item, &restore).await?;
    Ok(format!(
        "item {} of student {}: the hand mark is {} again",
        item.id,
        item.work.who.student,
        back.map_or_else(|| "none".to_owned(), |marks| marks.to_string())
    ))
}

/// The item of a journalled mark change.
fn item_of<'a>(work: &'a WorkOf, id: i64, subscale: Option<&'a str>) -> Item<'a> {
    Item { work, id, subscale }
}
