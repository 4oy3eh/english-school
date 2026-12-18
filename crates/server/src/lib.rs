//! HTTP server of the English School platform.
//!
//! The binary in `main.rs` only reads the configuration and serves the
//! [`router`]; everything testable lives here.

use axum::{Router, routing::get};

/// Builds the application router with every route of the server.
pub fn router() -> Router {
    Router::new().route("/health", get(health))
}

/// Liveness probe: answers `ok` while the process can serve requests.
async fn health() -> &'static str {
    "ok"
}

#[cfg(test)]
mod tests {
    use super::router;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_answers_ok() -> Result<(), Box<dyn std::error::Error>> {
        let response = router()
            .oneshot(Request::get("/health").body(Body::empty())?)
            .await?;

        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await?.to_bytes();
        assert_eq!(&body[..], b"ok");
        Ok(())
    }
}
