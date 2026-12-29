//! `import_exam_draft`: an exam of the content folder imported as a draft
//! by its folder's name, as the bank page's "content folder" does, with its
//! journal entry in the same transaction.

use rmcp::Json;
use serde_json::json;
use sqlx::PgPool;

use super::{ImportAnswer, ImportParams, checked_model, journalled, outline::problems};
use crate::{
    AppState,
    exams::{Exam, ImportError, Lookup, Which, find_exam, load_exam, stage_exam},
    mcp::{
        changes::outcome::{Outcome, server},
        shared::{ToolResult, app_address, exam_link, failed},
    },
};

/// Imports the exam of `params.folder` as a draft and journals it.
///
/// # Errors
///
/// The message for the model: a folder the listing does not give (with the
/// folders not in the bank yet), no exam file, an exam refused or in the
/// bank already, or the server's failure. Nothing was stored then.
pub async fn run(state: &AppState, params: ImportParams) -> ToolResult<ImportAnswer> {
    checked_model(&params.model_id)?;
    let file = match find_exam(state, &params.folder).await {
        Ok(Lookup::Found(file)) => file,
        Ok(Lookup::NotListed(folders)) => return Err(not_listed(&params.folder, &folders)),
        Ok(Lookup::NoExam(reason)) => return Err(format!("folder {}: {reason}", params.folder)),
        Err(error) => return Err(failed("read the content folder", &*error)),
    };
    let mut transaction = (state.pool.begin().await).map_err(server("start an import"))?;
    let staged = match stage_exam(&mut transaction, &file, &state.assets_dir).await {
        Ok(staged) => staged,
        Err(error) => return Err(refused(&state.pool, &params.folder, error).await),
    };
    let imported = staged.imported();
    let link = exam_link(&app_address(state), imported.id);
    let what = format!(
        "imported folder {} as draft exam {}",
        params.folder, imported.id
    );
    let outcome = Outcome::new(
        what,
        Some(link.clone()),
        json!({}),
        json!({ "exam": imported.id }),
    );
    let journal = (params.model_id.as_str(), "import_exam_draft");
    let change_id = match journalled(&mut transaction, journal, &params, &outcome).await {
        Ok(id) => id,
        Err(message) => {
            staged.discard().await;
            return Err(message);
        }
    };
    let imported =
        (staged.commit(transaction).await).map_err(|e| failed("commit an import", &e))?;
    tracing::info!(exam = imported.id, folder = params.folder, model = %params.model_id, "MCP exam draft imported");
    let exam = imported_exam(state, imported.id).await?;
    Ok(Json(ImportAnswer {
        exam_id: imported.id,
        change_id,
        title: exam.title.clone(),
        sections: imported.sections,
        items: imported.items,
        assets: imported.assets,
        clues: imported.clues,
        problems: problems(&exam),
        preview: link,
    }))
}

/// The exam just imported, read back with its problems.
async fn imported_exam(state: &AppState, id: i64) -> Result<Exam, String> {
    let mut connection = (state.pool.acquire().await).map_err(server("read the draft"))?;
    (load_exam(&mut connection, id, Which::Current).await)
        .map_err(|error| failed("read the draft", &*error))?
        .ok_or_else(|| failed("read the draft", &"the imported exam is gone"))
}

/// The message for a folder the listing does not give.
fn not_listed(folder: &str, folders: &[String]) -> String {
    if folders.is_empty() {
        format!(
            "no folder {folder:?} in the content folder's exams, and every exam there is in the \
             bank already"
        )
    } else {
        format!(
            "no folder {folder:?} in the content folder's exams; the folders not in the bank yet: \
             {}",
            folders.join(", ")
        )
    }
}

/// The message for an import refused with `error`.
async fn refused(pool: &PgPool, folder: &str, error: ImportError) -> String {
    match error {
        ImportError::AlreadyImported(source) => {
            let id = sqlx::query_scalar!("SELECT id FROM exams WHERE source_id = $1", source)
                .fetch_optional(pool)
                .await
                .ok()
                .flatten();
            let exam = id.map_or_else(String::new, |id| format!(" as exam {id}"));
            format!(
                "the exam of folder {folder} (id {source}) is in the bank already{exam}: change \
                 its draft with `edit_exam_draft`"
            )
        }
        ImportError::Format(_) | ImportError::Invalid(_) => {
            format!("folder {folder}: {error}; fix the file and call again")
        }
        ImportError::File(..) => format!("folder {folder}: a file cannot be read: {error}"),
        ImportError::Database(error) => failed("import an exam", &error),
    }
}
