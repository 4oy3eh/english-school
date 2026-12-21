//! The teacher's switch of the classroom network, the addresses students
//! open and a QR code of each.

use std::net::Ipv4Addr;

use axum::{
    Json,
    extract::{Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use qrcode::{QrCode, render::svg};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::Status;
use crate::{
    AppState,
    auth::{AuthSession, Role},
    login,
};

/// Tag of the classroom network operations in the OpenAPI document.
const TAG: &str = "network";

/// Side of the QR code in pixels: readable from the back of a classroom
/// when the teacher's screen is shown on a projector.
const QR_SIZE: u32 = 320;

/// The routes of the classroom network with their OpenAPI operations.
#[must_use]
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_network, set_network))
        .routes(routes!(qr_code))
}

/// Whether students on the network reach the app, and where.
#[derive(Serialize, ToSchema)]
struct NetworkState {
    /// Students on the network reach the app.
    open: bool,
    /// The server is on the network by its configuration (`SERVER_ADDR`);
    /// the switch cannot close it.
    fixed: bool,
    /// The addresses students open; empty while closed.
    addresses: Vec<Address>,
}

/// One address of the PC that students open.
#[derive(Serialize, ToSchema)]
struct Address {
    /// The network adapter ("Wi-Fi", "Ethernet"); empty when unknown.
    interface: String,
    /// The IPv4 address.
    ip: String,
    /// The login page at this address: what the QR code holds.
    url: String,
}

impl From<Status> for NetworkState {
    fn from(status: Status) -> Self {
        Self {
            open: status.open,
            fixed: status.fixed,
            addresses: status
                .interfaces
                .into_iter()
                .map(|interface| Address {
                    url: login_url(interface.ip, status.port),
                    interface: interface.name,
                    ip: interface.ip.to_string(),
                })
                .collect(),
        }
    }
}

/// The login page at `ip`.
fn login_url(ip: Ipv4Addr, port: u16) -> String {
    format!("http://{ip}:{port}/login")
}

/// Whether the app is open to the network, and its addresses.
#[utoipa::path(
    get,
    path = "/api/network",
    tag = TAG,
    responses(
        (status = OK, description = "The network state", body = NetworkState),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
    ),
)]
async fn get_network(
    auth: AuthSession,
    State(state): State<AppState>,
) -> Result<Json<NetworkState>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    Ok(Json(state.network.status().into()))
}

/// The switch's new position.
#[derive(Deserialize, ToSchema)]
struct NetworkSwitch {
    /// `true` opens the app to the network, `false` closes it.
    open: bool,
}

/// Opens the app to the network or closes it, without a restart.
#[utoipa::path(
    put,
    path = "/api/network",
    tag = TAG,
    request_body = NetworkSwitch,
    responses(
        (status = OK, description = "The new network state", body = NetworkState),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = CONFLICT, description = "No address of the PC could be opened"),
    ),
)]
async fn set_network(
    auth: AuthSession,
    State(state): State<AppState>,
    Json(switch): Json<NetworkSwitch>,
) -> Result<Json<NetworkState>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let network = state.network.clone();
    if !switch.open {
        network.close();
        return Ok(Json(network.status().into()));
    }
    match network.open(&crate::router(state)) {
        Ok(status) => Ok(Json(status.into())),
        Err(error) => {
            tracing::warn!(?error, "network: the app was not opened");
            Err(StatusCode::CONFLICT)
        }
    }
}

/// The address whose QR code is drawn.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct QrQuery {
    /// One of the addresses of [`NetworkState`].
    ip: String,
}

/// The QR code of the login page at one of the app's open addresses, as
/// SVG, dark on light whatever the theme so every phone reads it.
#[utoipa::path(
    get,
    path = "/api/network/qr",
    tag = TAG,
    params(QrQuery),
    responses(
        (status = OK, description = "The QR code", content_type = "image/svg+xml", body = String),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "Not an address the app is open on"),
    ),
)]
async fn qr_code(
    auth: AuthSession,
    State(state): State<AppState>,
    Query(query): Query<QrQuery>,
) -> Result<Response, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let status = state.network.status();
    let ip = status
        .interfaces
        .iter()
        .map(|interface| interface.ip)
        .find(|ip| ip.to_string() == query.ip)
        .ok_or(StatusCode::NOT_FOUND)?;
    let code = QrCode::new(login_url(ip, status.port)).map_err(|error| {
        tracing::error!(%error, "network: cannot make the QR code");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let image = code
        .render::<svg::Color<'_>>()
        .min_dimensions(QR_SIZE, QR_SIZE)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build();
    Ok(([(header::CONTENT_TYPE, "image/svg+xml")], image).into_response())
}
