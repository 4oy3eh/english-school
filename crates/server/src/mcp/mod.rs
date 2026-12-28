//! The MCP server (`docs/MCP.md`): the app's tools for Claude Code on the
//! same PC, at `/mcp` on the app's own port.
//!
//! MCP (Model Context Protocol) is an API for an AI harness: the server
//! lists its tools, each with a description and the JSON schemas of its
//! input and output, and the harness calls them as JSON-RPC over HTTP
//! (the Streamable HTTP transport). The tools call the same functions as
//! the HTTP handlers, with no second process.
//!
//! - Stateless: no session is kept between requests (protocol revision
//!   2026-07-28, and the same for older clients), so a restart of the app
//!   loses nothing; every answer is plain JSON, no event stream.
//! - Only from this PC with the worker token ([`guard`]).
//! - `rmcp` also refuses a `Host` that is not loopback (DNS rebinding) and
//!   any request a browser page sends (it carries an `Origin`).

mod ai_jobs;
mod ai_picture;
mod changes;
mod colouring;
mod drafts;
mod exam_parts;
mod explain;
mod flags;
mod guard;
mod inbox;
mod integrity_flags;
mod key;
mod lesson_status;
mod list_tests;
mod pipeline;
mod report;
mod server;
mod shared;
mod student_tests;
mod student_work;
mod students;
mod test_results;
mod test_status;
mod timeline;
mod views;

use std::sync::Arc;

use axum::{Router, middleware::from_fn_with_state};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
};

use crate::AppState;

pub use server::School;

/// Path of the MCP endpoint.
pub const PATH: &str = "/mcp";

/// The `/mcp` route over `state`, behind [`guard::guard`].
pub fn router(state: AppState) -> Router {
    let school = School::new(state.clone());
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .enforce_origin_validation();
    let service = StreamableHttpService::new(
        move || Ok(school.clone()),
        Arc::new(NeverSessionManager::default()),
        config,
    );
    Router::new()
        .route_service(PATH, service)
        // `route_layer`, not `layer`: the guard must cover `/mcp` only, never
        // the fallback, or every unknown path of the merged app would answer
        // 403 instead of 404.
        .route_layer(from_fn_with_state(state, guard::guard))
}
