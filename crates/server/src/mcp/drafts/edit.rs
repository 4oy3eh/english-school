//! `edit_exam_draft`: operations on an exam's draft, in order, all or none,
//! with the draft locked as the editor locks it. An exam with no draft gets
//! one copied from its current version (`locked_draft`): the published
//! version never changes.

use rmcp::Json;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::PgConnection;

use super::{
    Created, EditAnswer, EditParams, MAX_OPERATIONS, Operation, checked_model, journalled, outline,
};
use crate::{
    AppState,
    exams::{
        draft::{self, EditError, SectionContent},
        item::Item,
        locked_draft,
    },
    mcp::{
        changes::{
            MAX_REASON,
            outcome::{Outcome, server},
        },
        shared::{ToolResult, app_address, exam_link, failed},
    },
};

/// Runs the operations of `params` on the exam's draft and commits them
/// with their journal entry; the draft's outline after them.
///
/// # Errors
///
/// The message for the model: no such exam, an operation refused (which,
/// and why), or the server's failure. Nothing was changed then.
pub async fn run(state: &AppState, params: EditParams) -> ToolResult<EditAnswer> {
    checked(&params)?;
    let app = app_address(state);
    let mut transaction = (state.pool.begin().await).map_err(server("start a draft edit"))?;
    let (draft, made_draft) = (locked_draft(&mut transaction, params.exam_id).await)
        .map_err(server("find the draft"))?
        .ok_or_else(|| format!("no exam has id {}", params.exam_id))?;
    let created = apply_all(&mut transaction, draft, &params.operations).await?;
    let change_id = if made_draft || !params.operations.is_empty() {
        let after = json!({ "draft": draft, "made_draft": made_draft,
                            "created": created.iter().map(|each| each.id).collect::<Vec<_>>() });
        let link = exam_link(&app, params.exam_id);
        let outcome = Outcome::new(
            params.reason.trim().to_owned(),
            Some(link),
            json!({}),
            after,
        );
        let journal = (params.model_id.as_str(), "edit_exam_draft");
        Some(journalled(&mut transaction, journal, &params, &outcome).await?)
    } else {
        None
    };
    let contents = shown(&mut transaction, draft, &params.show).await?;
    transaction
        .commit()
        .await
        .map_err(server("commit a draft edit"))?;
    tracing::info!(exam = params.exam_id, operations = params.operations.len(), model = %params.model_id, "MCP exam draft edited");
    let mut connection = (state.pool.acquire().await).map_err(server("read the draft"))?;
    let draft = (outline(&mut connection, params.exam_id, &app).await)
        .map_err(|error| failed("read the draft", &*error))?
        .ok_or_else(|| failed("read the draft", &"the exam is gone"))?;
    Ok(Json(EditAnswer {
        change_id,
        made_draft,
        created,
        draft,
        contents,
    }))
}

/// Runs `operations` on `draft` in order; what each addition made.
async fn apply_all(
    connection: &mut PgConnection,
    draft: i64,
    operations: &[Operation],
) -> Result<Vec<Created>, String> {
    let mut created = Vec::new();
    for (number, operation) in (1_usize..).zip(operations) {
        let added = apply(connection, draft, operation)
            .await
            .map_err(|message| {
                format!(
                    "operation {number} ({}): {message}; nothing was changed",
                    name(operation)
                )
            })?;
        if let Some(id) = added {
            created.push(Created {
                operation: number,
                id,
            });
        }
    }
    Ok(created)
}

/// Refuses a missing model id or reason, or too many operations.
fn checked(params: &EditParams) -> Result<(), String> {
    checked_model(&params.model_id)?;
    let reason = params.reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON {
        return Err(format!(
            "`reason` must say why, in 1 to {MAX_REASON} characters"
        ));
    }
    if params.operations.len() > MAX_OPERATIONS {
        return Err(format!(
            "at most {MAX_OPERATIONS} operations a call; split them"
        ));
    }
    Ok(())
}

/// The name of `operation` as it is sent.
fn name(operation: &Operation) -> &'static str {
    match operation {
        Operation::SetItem { .. } => "set_item",
        Operation::AddItem { .. } => "add_item",
        Operation::RemoveItem { .. } => "remove_item",
        Operation::OrderItems { .. } => "order_items",
        Operation::SetSection { .. } => "set_section",
        Operation::AddSection { .. } => "add_section",
        Operation::RemoveSection { .. } => "remove_section",
        Operation::OrderSections { .. } => "order_sections",
    }
}

/// Runs `operation` on `draft`; the id of what it added, if anything.
async fn apply(
    connection: &mut PgConnection,
    draft: i64,
    operation: &Operation,
) -> Result<Option<i64>, String> {
    let missing = |what: &'static str, id: i64| move |error| refusal(error, what, id);
    match operation {
        Operation::SetItem { item_id, fields } => {
            let stored = (draft::item(connection, draft, *item_id).await)
                .map_err(missing("item", *item_id))?;
            let item = item_of(&with_fields(stored, fields)?)?;
            (draft::set_item(connection, draft, *item_id, item).await)
                .map_err(missing("item", *item_id))?;
            Ok(None)
        }
        Operation::AddItem { section_id, item } => {
            let item = item_of(item)?;
            let id = (draft::add_item(connection, draft, *section_id, &item).await)
                .map_err(missing("section", *section_id))?;
            Ok(Some(id))
        }
        Operation::RemoveItem { item_id } => {
            (draft::delete_item(connection, draft, *item_id).await)
                .map_err(missing("item", *item_id))?;
            Ok(None)
        }
        Operation::OrderItems {
            section_id,
            item_ids,
        } => {
            (draft::order_items(connection, draft, *section_id, item_ids).await)
                .map_err(missing("section", *section_id))?;
            Ok(None)
        }
        _ => apply_section(connection, draft, operation).await,
    }
}

/// Runs a section's `operation` on `draft`; the id of what it added.
async fn apply_section(
    connection: &mut PgConnection,
    draft: i64,
    operation: &Operation,
) -> Result<Option<i64>, String> {
    let missing = |id: i64| move |error| refusal(error, "section", id);
    match operation {
        Operation::SetSection { section_id, fields } => {
            let stored = (draft::section(connection, draft, *section_id).await)
                .map_err(missing(*section_id))?;
            let section = section_of(&with_fields(stored, fields)?)?;
            (draft::set_section(connection, draft, *section_id, &section).await)
                .map_err(missing(*section_id))?;
            Ok(None)
        }
        Operation::AddSection { section } => {
            let section = section_of(section)?;
            let id = (draft::add_section(connection, draft, &section).await).map_err(missing(0))?;
            Ok(Some(id))
        }
        Operation::RemoveSection { section_id } => {
            (draft::delete_section(connection, draft, *section_id).await)
                .map_err(missing(*section_id))?;
            Ok(None)
        }
        Operation::OrderSections { section_ids } => {
            (draft::order_sections(connection, draft, section_ids).await).map_err(missing(0))?;
            Ok(None)
        }
        _ => Err("not an operation on a section".to_owned()),
    }
}

/// The message for `error` of an operation on `what` `id`.
fn refusal(error: EditError, what: &str, id: i64) -> String {
    match error {
        EditError::NotFound => format!(
            "no {what} {id} in the draft: the draft's outline (`edit_exam_draft` with no \
             operations) lists its ids, new ones when the draft was made from a published version"
        ),
        EditError::FixedOrder => {
            format!("section {id}'s stimulus numbers its items, so their order is fixed")
        }
        EditError::BadOrder if id == 0 => "give every section id of the draft once".to_owned(),
        EditError::BadOrder => format!("give every item id of section {id} once"),
        EditError::Failed(error) => failed("edit a draft", &*error),
    }
}

/// `stored` with each top-level field of `fields` set over it.
fn with_fields(stored: Value, fields: &Value) -> Result<Value, String> {
    let Value::Object(fields) = fields else {
        return Err("`fields` must be an object of the fields to set".to_owned());
    };
    let mut object = match stored {
        Value::Object(object) => object,
        _ => Map::new(),
    };
    object.extend(fields.clone());
    Ok(Value::Object(object))
}

/// `value` checked to be an item; the item as JSON.
fn item_of(value: &Value) -> Result<Value, String> {
    let item = Item::deserialize(value).map_err(|error| format!("not an item: {error}"))?;
    serde_json::to_value(&item).map_err(|error| failed("store an item", &error))
}

/// `value` checked to be a section without its items.
fn section_of(value: &Value) -> Result<SectionContent, String> {
    SectionContent::deserialize(value).map_err(|error| format!("not a section: {error}"))
}

/// The stored content of each item of `ids` in `draft`.
async fn shown(
    connection: &mut PgConnection,
    draft: i64,
    ids: &[i64],
) -> Result<Vec<Value>, String> {
    let mut contents = Vec::with_capacity(ids.len());
    for id in ids {
        let content = (draft::item(connection, draft, *id).await)
            .map_err(|error| format!("`show`: {}", refusal(error, "item", *id)))?;
        contents.push(json!({ "item_id": id, "content": content }));
    }
    Ok(contents)
}
