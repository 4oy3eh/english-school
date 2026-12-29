//! `import_listening_clues`: the Listening clue times of an exam already in
//! the bank, read from its content folder's `assets-src/listening-clues.json`
//! and stored with every version's items (`exams::clues`), replacing the
//! clues they had. An exam imported since step 12 got them with the
//! import; this one is for exams imported before, or a clue file made
//! again. Journalled, never undone: calling it again replaces the clues.

use std::path::Path;

use rmcp::Json;
use serde_json::{Value, json};

use super::{CluesAnswer, CluesParams, checked_model, journalled};
use crate::{
    AppState,
    exams::{
        ImportError, Lookup,
        clues::{ClueFile, read_clues, store_clues},
        find_exam,
    },
    mcp::{
        changes::outcome::{Outcome, server},
        shared::{ToolResult, app_address, exam_link, failed},
    },
};

/// Stores the clues of `params.folder`'s exam and journals it.
///
/// # Errors
///
/// The message for the model: a folder the listing does not give, no exam
/// or clue file, an exam not in the bank, a clue file refused, or the
/// server's failure. Nothing was stored then.
pub async fn run(state: &AppState, params: CluesParams) -> ToolResult<CluesAnswer> {
    checked_model(&params.model_id)?;
    let folder = &params.folder;
    let (source, clues) = folder_clues(state, folder).await?;
    let mut transaction = (state.pool.begin().await).map_err(server("start a clue import"))?;
    let exam = sqlx::query_scalar!("SELECT id FROM exams WHERE source_id = $1", source)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(server("find the exam"))?
        .ok_or_else(|| {
            format!(
                "the exam of folder {folder} (id {source}) is not in the bank: \
                 `import_exam_draft` imports it with its clues"
            )
        })?;
    let stored = (store_clues(&mut transaction, exam, &clues).await)
        .map_err(|error| refused(folder, error))?;
    let link = exam_link(&app_address(state), exam);
    let what = format!(
        "stored the Listening clues of folder {folder} for {} questions of exam {exam}",
        stored.items
    );
    let outcome = Outcome::new(
        what,
        Some(link),
        json!({ "items": stored.replaced }),
        json!({ "exam": exam, "items": stored.items }),
    );
    let journal = (params.model_id.as_str(), "import_listening_clues");
    let change_id = journalled(&mut transaction, journal, &params, &outcome).await?;
    (transaction.commit().await).map_err(server("commit a clue import"))?;
    tracing::info!(exam, folder, items = stored.items, model = %params.model_id, "MCP Listening clues imported");
    Ok(Json(CluesAnswer {
        exam_id: exam,
        change_id,
        items: stored.items,
        clues: stored.clues,
        replaced: stored.replaced,
    }))
}

/// The exam id and the clue file of folder `folder`'s exam.
async fn folder_clues(state: &AppState, folder: &str) -> Result<(String, ClueFile), String> {
    let file = match find_exam(state, folder).await {
        Ok(Lookup::Found(file)) => file,
        Ok(Lookup::NotListed(_)) => {
            return Err(format!(
                "no folder {folder:?} in the content folder's exams"
            ));
        }
        Ok(Lookup::NoExam(reason)) => return Err(format!("folder {folder}: {reason}")),
        Err(error) => return Err(failed("read the content folder", &*error)),
    };
    let source = source_id(&file).await?;
    let clues = (read_clues(&file).await)
        .map_err(|error| refused(folder, error))?
        .ok_or_else(|| {
            format!(
                "folder {folder} has no assets-src/listening-clues.json: the content \
                 repository's tools/listening_clues.py makes it"
            )
        })?;
    Ok((source, clues))
}

/// The exam id of the exam file `file`.
async fn source_id(file: &Path) -> Result<String, String> {
    let text = (tokio::fs::read_to_string(file).await)
        .map_err(|error| format!("the exam file cannot be read: {error}"))?;
    let exam: Value =
        serde_json::from_str(&text).map_err(|error| format!("not an exam file: {error}"))?;
    (exam.get("id").and_then(Value::as_str))
        .map(|id| id.trim().to_owned())
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "the exam file has no id".to_owned())
}

/// The message for a clue file refused with `error`.
fn refused(folder: &str, error: ImportError) -> String {
    match error {
        ImportError::Database(error) => failed("store the clues", &error),
        other => format!("folder {folder}: {other}; fix the clue file and call again"),
    }
}
