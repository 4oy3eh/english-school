//! HTTP side of login: the session cookie and the `/api/login`,
//! `/api/logout` and `/api/me` routes.

use axum::{Json, Router, http::StatusCode, response::IntoResponse, routing::get, routing::post};
use axum_login::{AuthManagerLayer, AuthManagerLayerBuilder};
use serde::Serialize;
use sqlx::PgPool;
use tower_sessions::{
    Expiry, SessionManagerLayer,
    cookie::{SameSite, time::Duration},
};
use tower_sessions_sqlx_store::PostgresStore;

use crate::{
    AppState,
    auth::{AuthSession, Backend, Credentials, Role},
};

/// A session ends after this many days without a request.
pub const SESSION_DAYS: i64 = 30;

/// Session and login middleware over the application database.
///
/// The cookie is `HttpOnly` and `SameSite=Lax`. It is not `Secure` yet:
/// students reach the teacher's PC over plain HTTP on the school network
/// (see `docs/DECISIONS.md`).
#[must_use]
pub fn layer(pool: PgPool) -> AuthManagerLayer<Backend, PostgresStore> {
    let sessions = SessionManagerLayer::new(PostgresStore::new(pool.clone()))
        .with_http_only(true)
        .with_same_site(SameSite::Lax)
        .with_secure(false)
        .with_expiry(Expiry::OnInactivity(Duration::days(SESSION_DAYS)))
        // Inactivity counts from the last save: save on every request so an
        // active user stays logged in.
        .with_always_save(true);
    AuthManagerLayerBuilder::new(Backend::new(pool), sessions).build()
}

/// The login routes; they need [`layer`] around the router.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/me", get(me))
}

/// The logged-in user as `/api/me` returns it.
#[derive(Serialize)]
struct Me {
    username: String,
    role: Role,
}

/// Checks the credentials and starts a session: `204`, or `401` for an
/// unknown username or a wrong password (the same answer for both).
async fn login(auth: AuthSession, Json(credentials): Json<Credentials>) -> StatusCode {
    let user = match auth.authenticate(credentials).await {
        Ok(Some(user)) => user,
        Ok(None) => return StatusCode::UNAUTHORIZED,
        Err(error) => {
            tracing::error!(%error, "login: cannot check the credentials");
            return StatusCode::INTERNAL_SERVER_ERROR;
        }
    };
    match auth.login(&user).await {
        Ok(()) => StatusCode::NO_CONTENT,
        Err(error) => {
            tracing::error!(%error, user.id = user.id, "login: cannot start the session");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// Ends the session: `204`, also when nobody was logged in.
async fn logout(auth: AuthSession) -> StatusCode {
    match auth.logout().await {
        Ok(_) => StatusCode::NO_CONTENT,
        Err(error) => {
            tracing::error!(%error, "logout: cannot end the session");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// The logged-in user, or `401` without a session.
async fn me(auth: AuthSession) -> impl IntoResponse {
    match auth.user().await {
        Some(user) => Json(Me {
            username: user.username,
            role: user.role,
        })
        .into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}
