//! `compose_exam_draft`: a new exam made of copies of sections of the
//! bank's published exams (`exams::compose`), a draft only, journalled in
//! the same transaction and never undone.

use rmcp::Json;
use serde_json::json;
use sqlx::{Postgres, Transaction};

use super::{ComposeAnswer, ComposeParams, DraftView, checked_model, journalled, outline};
use crate::{
    AppState,
    exams::{
        compose::{ComposeError, Composition, stage_composed},
        content::{Level, from_text},
    },
    mcp::{
        changes::outcome::{Outcome, server},
        shared::{ToolResult, app_address, exam_link, failed},
    },
};

/// The levels by their names, for the message of a wrong one.
const LEVELS: &str = "PRE_A1_STARTERS, A1_MOVERS, A2_FLYERS, A2_KEY, B1_PRELIMINARY, B2_FIRST, \
                      C1_ADVANCED, C2_PROFICIENCY, IQ";

/// Makes the exam of `params` as a draft and journals it.
///
/// # Errors
///
/// The message for the model: an empty title, a wrong level, a section
/// that cannot be taken, or the server's failure. Nothing was stored then.
pub async fn run(state: &AppState, params: ComposeParams) -> ToolResult<ComposeAnswer> {
    checked_model(&params.model_id)?;
    let title = params.title.trim();
    if title.is_empty() {
        return Err("`title` is empty: name the new exam".into());
    }
    let level = from_text::<Level>(&params.level.trim().to_uppercase())
        .map_err(|_| format!("`level` {:?} is not one: {LEVELS}", params.level))?;
    let composition = Composition {
        title,
        level,
        sections: &params.sections,
    };
    let mut transaction = (state.pool.begin().await).map_err(server("start a composition"))?;
    let composed = match stage_composed(&mut transaction, composition, &state.assets_dir).await {
        Ok(composed) => composed,
        Err(ComposeError::Refused(message)) => return Err(message),
        Err(ComposeError::Failed(error)) => return Err(failed("compose an exam", &*error)),
    };
    let app = app_address(state);
    let (change_id, draft) = match committed(transaction, &params, composed.exam_id, &app).await {
        Ok(done) => done,
        Err(message) => {
            composed.discard().await;
            return Err(message);
        }
    };
    tracing::info!(exam = composed.exam_id, model = %params.model_id, "MCP exam draft composed");
    Ok(Json(ComposeAnswer {
        change_id,
        files: composed.files,
        minutes: "the official minutes of each paper until a teacher sets them in the bank; a \
                  test or lesson of a part sets `minutes`"
            .to_owned(),
        draft,
    }))
}

/// Journals the new exam `exam` of `params`, reads its outline and
/// commits: the journal's change and the outline.
async fn committed(
    mut transaction: Transaction<'_, Postgres>,
    params: &ComposeParams,
    exam: i64,
    app: &str,
) -> Result<(i64, DraftView), String> {
    let what = format!(
        "composed draft exam {exam} {:?} of {} sections",
        params.title.trim(),
        params.sections.len()
    );
    let outcome = Outcome::new(
        what,
        Some(exam_link(app, exam)),
        json!({}),
        json!({ "exam": exam }),
    );
    let journal = (params.model_id.as_str(), "compose_exam_draft");
    let change_id = journalled(&mut transaction, journal, params, &outcome).await?;
    let draft = outline(&mut transaction, exam, app)
        .await
        .map_err(|error| failed("read the draft", &*error))?
        .ok_or_else(|| failed("read the draft", &"the new exam is gone"))?;
    transaction
        .commit()
        .await
        .map_err(|error| failed("commit a composition", &error))?;
    Ok((change_id, draft))
}
