//! The web app built by Vite (`web/dist`), embedded in the exe (feature
//! `bundle`) and served for every path the other routes do not answer.

use axum::{
    body::Body,
    http::{HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rust_embed::{Embed, EmbeddedFile};

/// The files of `web/dist`: put into the binary by a release build, read
/// from the folder at run time by a debug build (rust-embed's default).
#[derive(Embed)]
#[folder = "../../web/dist/"]
struct WebApp;

/// The page that starts the app. It is also the answer for the app's own
/// routes (`/lessons/3`), which exist only in the browser, so a reload there
/// works.
const INDEX: &str = "index.html";

/// Vite names the files in `assets/` after a hash of their content: a
/// changed file gets a new name, so the browser may keep them for a year.
const HASHED_ASSET: &str = "public, max-age=31536000, immutable";

/// Every other file is checked with the server before it is used, so a new
/// exe never runs with the previous app's start page.
const REVALIDATE: &str = "no-cache";

/// Serves the embedded file at the request's path, or the app's start page
/// when there is none. A path under `/api` the API does not know stays `404`.
pub(crate) async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path == "api" || path.starts_with("api/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Some(file) = WebApp::get(path).filter(|_| !path.is_empty()) {
        let cache = if path.starts_with("assets/") {
            HASHED_ASSET
        } else {
            REVALIDATE
        };
        return file_response(file, cache);
    }
    match WebApp::get(INDEX) {
        Some(file) => file_response(file, REVALIDATE),
        None => (StatusCode::NOT_FOUND, "the web app was not built").into_response(),
    }
}

/// A `200` with the file's bytes, its content type (UTF-8 for text) and the
/// given `Cache-Control`. A release build's bytes are static: not copied.
fn file_response(file: EmbeddedFile, cache: &'static str) -> Response {
    let mime = file.metadata.mimetype();
    let content_type = if mime.starts_with("text/") {
        format!("{mime}; charset=utf-8")
    } else {
        mime.to_owned()
    };
    let content_type = HeaderValue::from_str(&content_type)
        .unwrap_or(HeaderValue::from_static("application/octet-stream"));
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, HeaderValue::from_static(cache)),
        ],
        Body::from(file.data),
    )
        .into_response()
}
