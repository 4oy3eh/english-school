//! `ai_job_picture`: a picture of an AI job Claude Code holds, as an MCP
//! image, so the job can be done where the app's files are out of reach (an
//! app on a server, through a tunnel) as well as on this PC.
//!
//! The answer has the image only, no `structuredContent`: Claude Code drops
//! the images of a result that has both.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use rmcp::model::{CallToolResult, ContentBlock};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::shared::failed;
use crate::AppState;

/// The input of `ai_job_picture`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// The job, as `next_ai_job` gave it.
    pub job_id: i64,
    /// One of the file names in the job's `input.pictures`.
    pub name: String,
}

/// The picture `params.name` of the job Claude Code holds.
///
/// # Errors
///
/// The message for the model: a job not held, a name not among the job's
/// pictures, a kind of file a model cannot see, or the server failed.
pub async fn run(state: &AppState, params: Params) -> Result<CallToolResult, String> {
    let id = params.job_id;
    let input = sqlx::query_scalar!(
        "SELECT input FROM ai_jobs WHERE id = $1 AND status = 'running' AND provider = $2",
        id,
        crate::ai::provider::ProviderName::ClaudeCode.as_str()
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| failed("read an AI job", &error))?
    .ok_or_else(|| {
        format!("you do not hold job {id}: take one with `next_ai_job` and ask for its pictures")
    })?;
    let pictures = pictures_of(&input);
    if !pictures.contains(&params.name.as_str()) {
        return Err(format!(
            "job {id} has no picture named {:?}; its pictures: {pictures:?}",
            params.name
        ));
    }
    let mime = mime_of(&params.name)
        .ok_or_else(|| format!("{:?} is not a PNG, JPEG, GIF or WebP picture", params.name))?;
    let bytes = tokio::fs::read(state.assets_dir.join(&params.name))
        .await
        .map_err(|error| failed("read a picture", &error))?;
    Ok(CallToolResult::success(vec![ContentBlock::image(
        STANDARD.encode(bytes),
        mime,
    )]))
}

/// The file names of a job's `input.pictures`: names the server wrote
/// (`<asset id>.<extension>`), never a path.
fn pictures_of(input: &Value) -> Vec<&str> {
    (input["pictures"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .filter(|name| !name.contains(['/', '\\']) && !name.starts_with('.'))
        .collect()
}

/// The MIME type of a picture a model can see, by its extension.
fn mime_of(name: &str) -> Option<&'static str> {
    let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{mime_of, pictures_of};

    #[test]
    fn only_the_jobs_own_file_names_and_pictures_a_model_sees() {
        let input = json!({ "pictures": ["12.png", "../pgpass", "a\\b.png", ".hidden", 3] });
        assert_eq!(pictures_of(&input), ["12.png"]);
        assert_eq!(pictures_of(&json!({})), Vec::<&str>::new());
        assert_eq!(mime_of("7.JPG"), Some("image/jpeg"));
        assert_eq!(mime_of("7.svg"), None);
        assert_eq!(mime_of("noextension"), None);
    }
}
