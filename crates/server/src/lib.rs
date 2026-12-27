//! HTTP server of the English School platform.
//!
//! The binary in `main.rs` only reads the configuration, starts the
//! [`db::Database`] and serves the [`router`]; everything testable lives here.

pub mod ai;
pub mod assignments;
pub mod attempts;
pub mod auth;
pub mod backup;
pub mod client;
pub mod db;
pub mod exams;
pub mod explanations;
pub mod flashcards;
#[cfg(feature = "bundle")]
mod frontend;
pub mod grading;
pub mod integrity;
pub mod lessons;
pub mod link_throttle;
pub mod login;
pub mod mcp;
pub mod network;
pub mod results;
pub mod students;
pub mod throttle;

use std::{path::PathBuf, sync::Arc};

use axum::{Router, extract::State, http::StatusCode, routing::get};
use sqlx::PgPool;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

/// Shared state of every request handler.
#[derive(Clone)]
pub struct AppState {
    /// Connection pool of the application database.
    pub pool: PgPool,
    /// FSRS model and grading factors of the flashcards.
    pub scheduler: Arc<flashcards::Scheduler>,
    /// Directory of the exams' pictures and recordings ([`exams::ASSETS_DIR`]
    /// in the [`data_dir`] when the server runs).
    pub assets_dir: PathBuf,
    /// The open lesson rooms (in memory).
    pub lessons: Arc<lessons::Rooms>,
    /// Failed logins per username (in memory).
    pub login_throttle: Arc<throttle::LoginThrottle>,
    /// Unknown test links per client address (in memory).
    pub link_throttle: Arc<link_throttle::LinkThrottle>,
    /// The classroom network switch; closed on every start.
    pub network: Arc<network::Network>,
    /// The AI providers the app calls and the skill's worker token; none
    /// and empty until `main` sets them (`ai::Ai`).
    pub ai: Arc<ai::Ai>,
}

impl AppState {
    /// State over `pool` with the flashcard factors in `config` and the exam
    /// files in `assets_dir`.
    ///
    /// # Errors
    ///
    /// Fails when the FSRS model cannot be built.
    pub fn new(
        pool: PgPool,
        config: flashcards::Config,
        assets_dir: PathBuf,
    ) -> Result<Self, db::Error> {
        Ok(Self {
            pool,
            scheduler: Arc::new(flashcards::Scheduler::new(config)?),
            assets_dir,
            lessons: Arc::default(),
            login_throttle: Arc::default(),
            link_throttle: Arc::default(),
            network: Arc::default(),
            ai: Arc::default(),
        })
    }
}

/// Directory of everything the server keeps between runs: the embedded
/// database, its password and the exams' files.
///
/// The exe (feature `bundle`) keeps it in `%LOCALAPPDATA%\EnglishSchool`,
/// which any Windows user may write and which does not depend on where the
/// exe was started from; a development build in `.data` under the working
/// directory.
///
/// # Errors
///
/// Fails in the exe when `LOCALAPPDATA` is not set (not Windows).
pub fn data_dir() -> Result<PathBuf, db::Error> {
    if cfg!(feature = "bundle") {
        let local = std::env::var_os("LOCALAPPDATA")
            .ok_or("LOCALAPPDATA is not set: the exe runs on Windows only")?;
        Ok(PathBuf::from(local).join("EnglishSchool"))
    } else {
        Ok(PathBuf::from(".data"))
    }
}

/// Root of the OpenAPI document; the operations come from the routes.
#[derive(OpenApi)]
#[openapi(
    info(title = "English School API"),
    // The WebSocket messages are no request or response body of an HTTP
    // operation, so they are listed by hand for the frontend's generator.
    components(schemas(lessons::messages::ClientMessage, lessons::messages::ServerMessage))
)]
struct ApiDoc;

/// The `/api` routes and the OpenAPI document built from the same handlers,
/// so the document cannot list a route the server does not serve.
fn api() -> (Router<AppState>, utoipa::openapi::OpenApi) {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .merge(login::routes())
        .merge(flashcards::routes())
        .merge(exams::routes())
        .merge(lessons::routes())
        .merge(students::routes())
        .merge(assignments::routes())
        .merge(attempts::routes())
        .merge(results::routes())
        .merge(integrity::routes())
        .merge(network::routes())
        .merge(ai::routes())
        .merge(explanations::routes())
        .split_for_parts()
}

/// The OpenAPI document of the `/api` routes; `server openapi` writes it for
/// the frontend code generator.
#[must_use]
pub fn openapi() -> utoipa::openapi::OpenApi {
    api().1
}

/// Builds the application router with every route of the server, behind the
/// session and login middleware, and the MCP server at `/mcp` ([`mcp`]).
/// The exe (feature `bundle`) serves the embedded web app for every other
/// path. Serve it with
/// `into_make_service_with_connect_info::<SocketAddr>()`, so that
/// [`client::ClientAddr`] knows the peer.
pub fn router(state: AppState) -> Router {
    let login_layer = login::layer(state.pool.clone());
    let (api_routes, _) = api();
    let routes = Router::new()
        .route("/health", get(health))
        .merge(api_routes);
    #[cfg(feature = "bundle")]
    let routes = routes.fallback(frontend::serve);
    // `/mcp` needs no session: it signs in with the worker token.
    let mcp = mcp::router(state.clone());
    routes.with_state(state).layer(login_layer).merge(mcp)
}

/// Health probe: `ok` while the process serves requests and the database
/// answers a query, `503` when it does not.
async fn health(State(state): State<AppState>) -> (StatusCode, &'static str) {
    match sqlx::query_scalar!(r#"SELECT 1 AS "one!""#)
        .fetch_one(&state.pool)
        .await
    {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(error) => {
            tracing::warn!(%error, "health check: database unavailable");
            (StatusCode::SERVICE_UNAVAILABLE, "database unavailable")
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::Duration};

    use super::{AppState, flashcards::Config, router};
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_is_unavailable_without_a_database() -> Result<(), crate::db::Error> {
        // Port 1 is closed: every connection attempt is refused at once.
        let pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_secs(2))
            .connect_lazy("postgres://127.0.0.1:1/none")?;

        let response = router(AppState::new(pool, Config::default(), PathBuf::new())?)
            .oneshot(Request::get("/health").body(Body::empty())?)
            .await?;

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        Ok(())
    }

    /// Every route of the API, in the OpenAPI document's order.
    const API_ROUTES: [&str; 80] = [
        "/api/ai/feedback-language",
        "/api/ai/jobs/claim",
        "/api/ai/jobs/{id}/failure",
        "/api/ai/jobs/{id}/result",
        "/api/ai/providers",
        "/api/assignments",
        "/api/assignments/exams",
        "/api/assignments/{id}",
        "/api/assignments/{id}/key-proposals",
        "/api/assignments/{id}/key-proposals/{proposal_id}/approve",
        "/api/assignments/{id}/key-proposals/{proposal_id}/reject",
        "/api/assignments/{id}/lesson",
        "/api/assignments/{id}/link",
        "/api/assignments/{id}/results",
        "/api/assignments/{id}/results.csv",
        "/api/assignments/{id}/start",
        "/api/assignments/{id}/stop",
        "/api/assignments/{id}/students/{student_id}/behaviour",
        "/api/assignments/{id}/students/{student_id}/choices/{item_id}",
        "/api/assignments/{id}/students/{student_id}/feedback",
        "/api/assignments/{id}/students/{student_id}/feedback/ai",
        "/api/assignments/{id}/students/{student_id}/marks/{item_id}",
        "/api/assignments/{id}/students/{student_id}/marks/{item_id}/ai",
        "/api/assignments/{id}/students/{student_id}/marks/{item_id}/key",
        "/api/assignments/{id}/students/{student_id}/marks/{item_id}/subscales/{name}",
        "/api/assignments/{id}/students/{student_id}/reset",
        "/api/assignments/{id}/students/{student_id}/time",
        "/api/assignments/{id}/students/{student_id}/work",
        "/api/cards/due",
        "/api/cards/{id}/review",
        "/api/decks",
        "/api/decks/{id}/cards",
        "/api/decks/{id}/cards/{card_id}",
        "/api/exams",
        "/api/exams/content-folder",
        "/api/exams/content-folder/import",
        "/api/exams/import",
        "/api/exams/{id}",
        "/api/exams/{id}/assets",
        "/api/exams/{id}/assets/{name}",
        "/api/exams/{id}/copy",
        "/api/exams/{id}/draft",
        "/api/exams/{id}/draft/items/{item_id}",
        "/api/exams/{id}/draft/order",
        "/api/exams/{id}/draft/sections",
        "/api/exams/{id}/draft/sections/{section_id}",
        "/api/exams/{id}/draft/sections/{section_id}/items",
        "/api/exams/{id}/draft/sections/{section_id}/order",
        "/api/exams/{id}/explanations",
        "/api/exams/{id}/export",
        "/api/exams/{id}/papers",
        "/api/exams/{id}/publish",
        "/api/exams/{id}/unpublish",
        "/api/explanations",
        "/api/explanations/drafts",
        "/api/explanations/{job_id}/review",
        "/api/groups",
        "/api/groups/{id}",
        "/api/lessons",
        "/api/lessons/{id}/exam",
        "/api/lessons/{id}/ws",
        "/api/links/{season}/{name}",
        "/api/links/{season}/{name}/claim",
        "/api/login",
        "/api/logout",
        "/api/me",
        "/api/my/assignments",
        "/api/my/assignments/{id}/join",
        "/api/my/attempts/{id}",
        "/api/my/attempts/{id}/answers/{item_id}",
        "/api/my/attempts/{id}/events",
        "/api/my/attempts/{id}/resume",
        "/api/my/attempts/{id}/section",
        "/api/my/attempts/{id}/submit",
        "/api/my/attempts/{id}/tracks/{section_id}",
        "/api/network",
        "/api/network/qr",
        "/api/students",
        "/api/students/{id}/lock",
        "/api/students/{id}/password",
    ];

    #[test]
    fn openapi_lists_every_api_route() {
        let document = super::openapi();
        let paths: Vec<&str> = document.paths.paths.keys().map(String::as_str).collect();
        assert_eq!(paths, API_ROUTES);
    }
}
