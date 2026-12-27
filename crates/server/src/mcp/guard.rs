//! Who may call `/mcp`: a process on the same PC holding the worker token.
//!
//! The client's address must be loopback. [`ClientAddr`] already takes the
//! address a reverse proxy saw instead of the proxy's own, so a request
//! that came through Caddy from outside is refused too; the classroom
//! network's listeners never reach the tools. Then the request must carry
//! the worker token (`crate::ai::skill::TOKEN_FILE`), as the AI skill's
//! routes do.

use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{AppState, ai::skill::authorize, client::ClientAddr};

/// Lets a request through to the MCP service only from loopback with the
/// worker token: `403` from any other address (unknown included), `401`
/// without the token or with a wrong one.
pub async fn guard(
    State(state): State<AppState>,
    client: ClientAddr,
    request: Request,
    next: Next,
) -> Response {
    if !client.0.is_some_and(|ip| ip.is_loopback()) {
        tracing::warn!(%client, "MCP refused: not from this PC");
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Err(status) = authorize(request.headers(), &state.ai.worker_token) {
        tracing::warn!(%client, "MCP refused: no worker token or a wrong one");
        return status.into_response();
    }
    next.run(request).await
}
