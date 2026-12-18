//! HTTP server of the English School platform.
//!
//! The binary in `main.rs` only reads the configuration, starts the
//! [`db::Database`] and serves the [`router`]; everything testable lives here.

pub mod auth;
pub mod db;
pub mod login;

use axum::{Router, extract::State, http::StatusCode, routing::get};
use sqlx::PgPool;

/// Shared state of every request handler.
#[derive(Clone)]
pub struct AppState {
    /// Connection pool of the application database.
    pub pool: PgPool,
}

/// Builds the application router with every route of the server, behind the
/// session and login middleware.
pub fn router(state: AppState) -> Router {
    let login_layer = login::layer(state.pool.clone());
    Router::new()
        .route("/health", get(health))
        .merge(login::routes())
        .with_state(state)
        .layer(login_layer)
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
    use std::time::Duration;

    use super::{AppState, router};
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_is_unavailable_without_a_database() -> Result<(), Box<dyn std::error::Error>> {
        // Port 1 is closed: every connection attempt is refused at once.
        let pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_secs(2))
            .connect_lazy("postgres://127.0.0.1:1/none")?;

        let response = router(AppState { pool })
            .oneshot(Request::get("/health").body(Body::empty())?)
            .await?;

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        Ok(())
    }
}
