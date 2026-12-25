//! HTTP side of login: the session cookie and the `/api/login`,
//! `/api/logout` and `/api/me` routes.

use std::time::Instant;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use axum_login::{AuthManagerLayer, AuthManagerLayerBuilder};
use serde::Serialize;
use sqlx::PgPool;
use tower_sessions::{
    Expiry, SessionManagerLayer,
    cookie::{SameSite, time::Duration},
};
use tower_sessions_sqlx_store::PostgresStore;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    AppState,
    auth::{AuthSession, Backend, Credentials, Role, User},
    client::{ClientAddr, user_agent},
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

/// Tag of the login operations in the OpenAPI document.
const TAG: &str = "login";

/// The login routes with their OpenAPI operations; they need [`layer`]
/// around the router.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(login))
        .routes(routes!(logout))
        .routes(routes!(me))
}

/// The logged-in user as `/api/me` returns it.
#[derive(Serialize, ToSchema)]
struct Me {
    /// Login name as it was created.
    username: String,
    /// What the user may do.
    role: Role,
}

/// The logged-in user if they have `role`: `401` without a session, `403`
/// for another role.
///
/// # Errors
///
/// The status to answer when the user may not make the request.
pub async fn require(auth: &AuthSession, role: Role) -> Result<User, StatusCode> {
    match auth.user().await {
        Some(user) if user.role == role => Ok(user),
        Some(_) => Err(StatusCode::FORBIDDEN),
        None => Err(StatusCode::UNAUTHORIZED),
    }
}

/// Checks the credentials and starts a session: `204`, `401` for an unknown
/// username or a wrong password (the same answer for both), or `429` while
/// the username waits after too many failures ([`crate::throttle`]). A
/// login is logged with the client's address and User-Agent, never the
/// password.
#[utoipa::path(
    post,
    path = "/api/login",
    tag = TAG,
    request_body = Credentials,
    responses(
        (status = NO_CONTENT, description = "Logged in; the response sets the session cookie"),
        (status = UNAUTHORIZED, description = "Unknown username or wrong password"),
        (status = TOO_MANY_REQUESTS, description = "Too many failed logins in a row: try again after `Retry-After` seconds, or ask a teacher to lift the wait"),
    ),
)]
async fn login(
    auth: AuthSession,
    State(state): State<AppState>,
    client: ClientAddr,
    headers: HeaderMap,
    Json(credentials): Json<Credentials>,
) -> Response {
    let throttle = &state.login_throttle;
    let username = credentials.username.clone();
    if let Some(left) = throttle.wait_left(&username, Instant::now()) {
        let seconds = left.as_secs().saturating_add(1).to_string();
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [(header::RETRY_AFTER, seconds)],
        )
            .into_response();
    }
    let user = match auth.authenticate(credentials).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            throttle.failed(&username, Instant::now());
            return StatusCode::UNAUTHORIZED.into_response();
        }
        Err(error) => {
            tracing::error!(%error, "login: cannot check the credentials");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    throttle.clear(&username);
    match auth.login(&user).await {
        Ok(()) => {
            tracing::info!(
                user = user.id,
                role = user.role.as_str(),
                %client,
                user_agent = user_agent(&headers),
                "login"
            );
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => {
            tracing::error!(%error, user.id = user.id, "login: cannot start the session");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// Ends the session: `204`, also when nobody was logged in.
#[utoipa::path(
    post,
    path = "/api/logout",
    tag = TAG,
    responses((status = NO_CONTENT, description = "Logged out")),
)]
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
#[utoipa::path(
    get,
    path = "/api/me",
    tag = TAG,
    responses(
        (status = OK, description = "The logged-in user", body = Me),
        (status = UNAUTHORIZED, description = "No session"),
    ),
)]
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
