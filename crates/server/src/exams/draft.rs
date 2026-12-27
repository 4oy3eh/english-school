//! The changes of an exam's draft, each in the caller's transaction on the
//! draft it locked: the editor's routes (`edit.rs`) and Claude Code's
//! `edit_exam_draft` (`crate::mcp`) call the same functions.
//!
//! Every change is checked for its shape only (the content types). What
//! stops a draft from being published (a broken answer key, a missing
//! picture) is listed with the exam (`Exam::problems`), so a half-finished
//! item is saved rather than lost. Fields the server does not know yet
//! (spelling rules, replay limits) are kept on a changed item or stimulus
//! while its kind stays the same.

use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::content::{ReportedSkill, Skill, Stimulus, to_text};

/// A section of a draft without its items.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SectionContent {
    /// Title, such as "Listening Part 2".
    pub title: String,
    /// The skill of the paper it belongs to.
    pub skill: Skill,
    /// The skill its marks are reported under, when not its paper's.
    pub reported_skill: Option<ReportedSkill>,
    /// What the items refer to.
    pub stimulus: Stimulus,
}

/// Why a change of the draft was refused or failed.
#[derive(Debug)]
pub enum EditError {
    /// No such section or item in the draft.
    NotFound,
    /// The stimulus numbers the items in its own order.
    FixedOrder,
    /// An order that does not name every section or item once.
    BadOrder,
    /// The database failed, or a stored row no longer reads.
    Failed(crate::db::Error),
}

impl From<sqlx::Error> for EditError {
    fn from(error: sqlx::Error) -> Self {
        Self::Failed(error.into())
    }
}

impl From<serde_json::Error> for EditError {
    fn from(error: serde_json::Error) -> Self {
        Self::Failed(error.into())
    }
}

/// `new` as it is stored over `stored`: the fields of `stored` that `new`
/// does not have are kept while their kind (the value of `tag`) is the
/// same.
#[must_use]
pub fn merged(stored: Option<Value>, new: Value, tag: &str) -> Value {
    match (stored, new) {
        (Some(Value::Object(mut old)), Value::Object(new)) if old.get(tag) == new.get(tag) => {
            old.extend(new);
            Value::Object(old)
        }
        (_, new) => new,
    }
}

/// The stored columns of `section`: skill, reported skill and stimulus, the
/// stimulus merged over the `stored` one.
fn section_columns(
    section: &SectionContent,
    stored: Option<Value>,
) -> Result<(String, Option<String>, Value), EditError> {
    let skill = to_text(&section.skill)?;
    let reported = (section.reported_skill.as_ref()).map(to_text).transpose()?;
    let stimulus = merged(stored, serde_json::to_value(&section.stimulus)?, "kind");
    Ok((skill, reported, stimulus))
}

/// Adds `section` without items at the end of `draft`; its id.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn add_section(
    connection: &mut PgConnection,
    draft: i64,
    section: &SectionContent,
) -> Result<i64, EditError> {
    let (skill, reported, stimulus) = section_columns(section, None)?;
    Ok(sqlx::query_scalar!(
        "INSERT INTO exam_sections (version_id, position, title, skill, reported_skill, stimulus)
         VALUES ($1, (SELECT count(*)::int FROM exam_sections WHERE version_id = $1),
                 $2, $3, $4, $5)
         RETURNING id",
        draft,
        section.title.trim(),
        skill,
        reported,
        stimulus
    )
    .fetch_one(connection)
    .await?)
}

/// Section `id` of `draft` as the editor sends it: title, skill, reported
/// skill and stimulus.
///
/// # Errors
///
/// [`EditError::NotFound`] when the draft has no such section.
pub async fn section(
    connection: &mut PgConnection,
    draft: i64,
    id: i64,
) -> Result<Value, EditError> {
    let row = sqlx::query!(
        "SELECT title, skill, reported_skill, stimulus FROM exam_sections
         WHERE id = $1 AND version_id = $2",
        id,
        draft
    )
    .fetch_optional(connection)
    .await?
    .ok_or(EditError::NotFound)?;
    Ok(json!({
        "title": row.title, "skill": row.skill,
        "reported_skill": row.reported_skill, "stimulus": row.stimulus,
    }))
}

/// Sets the title, skill and stimulus of section `id` of `draft`.
///
/// # Errors
///
/// [`EditError::NotFound`] when the draft has no such section.
pub async fn set_section(
    connection: &mut PgConnection,
    draft: i64,
    id: i64,
    section: &SectionContent,
) -> Result<(), EditError> {
    let stored = sqlx::query_scalar!(
        "SELECT stimulus FROM exam_sections WHERE id = $1 AND version_id = $2",
        id,
        draft
    )
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(EditError::NotFound)?;
    let (skill, reported, stimulus) = section_columns(section, Some(stored))?;
    sqlx::query!(
        "UPDATE exam_sections SET title = $2, skill = $3, reported_skill = $4, stimulus = $5
         WHERE id = $1",
        id,
        section.title.trim(),
        skill,
        reported,
        stimulus
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Removes section `id` of `draft` with its items.
///
/// # Errors
///
/// [`EditError::NotFound`] when the draft has no such section.
pub async fn delete_section(
    connection: &mut PgConnection,
    draft: i64,
    id: i64,
) -> Result<(), EditError> {
    let position = sqlx::query_scalar!(
        "DELETE FROM exam_sections WHERE id = $1 AND version_id = $2 RETURNING position",
        id,
        draft
    )
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(EditError::NotFound)?;
    sqlx::query!(
        "UPDATE exam_sections SET position = position - 1 WHERE version_id = $1 AND position > $2",
        draft,
        position
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Puts the sections of `draft` in `order`.
///
/// # Errors
///
/// [`EditError::BadOrder`] unless `order` names every section once.
pub async fn order_sections(
    connection: &mut PgConnection,
    draft: i64,
    order: &[i64],
) -> Result<(), EditError> {
    let ids = sqlx::query_scalar!("SELECT id FROM exam_sections WHERE version_id = $1", draft)
        .fetch_all(&mut *connection)
        .await?;
    check_order(&ids, order)?;
    sqlx::query!(
        "UPDATE exam_sections s SET position = (o.number - 1)::int
         FROM unnest($1::bigint[]) WITH ORDINALITY AS o(id, number)
         WHERE s.id = o.id",
        order
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// [`EditError::BadOrder`] unless `order` names each of `ids` once.
fn check_order(ids: &[i64], order: &[i64]) -> Result<(), EditError> {
    let mut given = order.to_vec();
    given.sort_unstable();
    let mut wanted = ids.to_vec();
    wanted.sort_unstable();
    if given == wanted {
        Ok(())
    } else {
        Err(EditError::BadOrder)
    }
}

/// Adds an item of `content` (an `Item` as JSON) at the end of section
/// `section` of `draft`; its id.
///
/// # Errors
///
/// [`EditError::NotFound`] when the draft has no such section.
pub async fn add_item(
    connection: &mut PgConnection,
    draft: i64,
    section: i64,
    content: &Value,
) -> Result<i64, EditError> {
    sqlx::query_scalar!(
        "INSERT INTO exam_items (section_id, position, content)
         SELECT s.id, (SELECT count(*)::int FROM exam_items WHERE section_id = s.id), $3
         FROM exam_sections s WHERE s.id = $1 AND s.version_id = $2
         RETURNING id",
        section,
        draft,
        content
    )
    .fetch_optional(connection)
    .await?
    .ok_or(EditError::NotFound)
}

/// Puts the items of section `section` of `draft` in `order`.
///
/// # Errors
///
/// [`EditError::NotFound`] for no such section, [`EditError::FixedOrder`]
/// where the stimulus numbers the items ([`Stimulus::fixes_item_order`]),
/// [`EditError::BadOrder`] unless `order` names every item once.
pub async fn order_items(
    connection: &mut PgConnection,
    draft: i64,
    section: i64,
    order: &[i64],
) -> Result<(), EditError> {
    let stimulus = sqlx::query_scalar!(
        "SELECT stimulus FROM exam_sections WHERE id = $1 AND version_id = $2",
        section,
        draft
    )
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(EditError::NotFound)?;
    let stimulus: Stimulus = serde_json::from_value(stimulus)?;
    if stimulus.fixes_item_order() {
        return Err(EditError::FixedOrder);
    }
    let ids = sqlx::query_scalar!("SELECT id FROM exam_items WHERE section_id = $1", section)
        .fetch_all(&mut *connection)
        .await?;
    check_order(&ids, order)?;
    sqlx::query!(
        "UPDATE exam_items i SET position = (o.number - 1)::int
         FROM unnest($1::bigint[]) WITH ORDINALITY AS o(id, number)
         WHERE i.id = o.id",
        order
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// The stored content of item `id` of `draft`.
///
/// # Errors
///
/// [`EditError::NotFound`] when the draft has no such item.
pub async fn item(connection: &mut PgConnection, draft: i64, id: i64) -> Result<Value, EditError> {
    sqlx::query_scalar!(
        "SELECT i.content FROM exam_items i JOIN exam_sections s ON s.id = i.section_id
         WHERE i.id = $1 AND s.version_id = $2",
        id,
        draft
    )
    .fetch_optional(connection)
    .await?
    .ok_or(EditError::NotFound)
}

/// Sets item `id` of `draft` to `content` (an `Item` as JSON), merged over
/// the stored one.
///
/// # Errors
///
/// [`EditError::NotFound`] when the draft has no such item.
pub async fn set_item(
    connection: &mut PgConnection,
    draft: i64,
    id: i64,
    content: Value,
) -> Result<(), EditError> {
    let stored = item(connection, draft, id).await?;
    sqlx::query!(
        "UPDATE exam_items SET content = $2 WHERE id = $1",
        id,
        merged(Some(stored), content, "item_type")
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Removes item `id` of `draft`.
///
/// # Errors
///
/// [`EditError::NotFound`] when the draft has no such item.
pub async fn delete_item(
    connection: &mut PgConnection,
    draft: i64,
    id: i64,
) -> Result<(), EditError> {
    let removed = sqlx::query!(
        "DELETE FROM exam_items i USING exam_sections s
         WHERE i.id = $1 AND s.id = i.section_id AND s.version_id = $2
         RETURNING i.section_id, i.position",
        id,
        draft
    )
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(EditError::NotFound)?;
    sqlx::query!(
        "UPDATE exam_items SET position = position - 1 WHERE section_id = $1 AND position > $2",
        removed.section_id,
        removed.position
    )
    .execute(connection)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{check_order, merged};
    use serde_json::json;

    #[test]
    fn unknown_fields_stay_while_the_kind_does() {
        let stored = json!({ "item_type": "gap_fill", "prompt": "a", "spelling": "strict" });
        let same = merged(
            Some(stored.clone()),
            json!({ "item_type": "gap_fill", "prompt": "b" }),
            "item_type",
        );
        assert_eq!(
            same,
            json!({ "item_type": "gap_fill", "prompt": "b", "spelling": "strict" })
        );
        let other = merged(
            Some(stored),
            json!({ "item_type": "matching", "prompt": "b" }),
            "item_type",
        );
        assert_eq!(other, json!({ "item_type": "matching", "prompt": "b" }));
    }

    #[test]
    fn an_order_names_every_id_once() {
        assert!(check_order(&[3, 1, 2], &[2, 3, 1]).is_ok());
        assert!(check_order(&[3, 1, 2], &[2, 3]).is_err());
        assert!(check_order(&[3, 1], &[3, 3]).is_err());
    }
}
