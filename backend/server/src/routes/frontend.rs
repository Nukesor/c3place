use axum::{
    body::Body,
    extract::Path,
    http::header,
    response::{IntoResponse, Response},
};
use http::HeaderValue;
#[cfg(feature = "release")]
use include_dir::{Dir, include_dir};

use crate::route_prelude::*;

/// Load the the whole frontend `dist` folder into the binary.
#[cfg(feature = "release")]
static FRONTEND_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/static/frontend");

/// Serve all statically included files of the frontend.
///
/// Returns [`ApiError::PathNotFound`] in case a path does not exist.
#[cfg(feature = "release")]
pub async fn frontend_files(path: Option<Path<String>>) -> Result<impl IntoResponse, ApiError> {
    // Extract path or default to empty string for root route
    let path_str = path.map(|Path(p)| p).unwrap_or_default();

    // Remove leading slashes and ./
    let mut path = path_str.trim_start_matches('/');

    // If the path is empty, i.e. the path is either empty or a literal `/`, we default to the
    // index.html.
    if path.is_empty() {
        path = "index.html"
    }

    let mut mime_type: String = mime_guess::from_path(path)
        .first_or_text_plain()
        .as_ref()
        .to_string();

    // In case there's no such file on the backend, we default to the index.html
    // and let dioxus handle the routing.
    let file = match FRONTEND_DIR.get_file(path) {
        None => {
            mime_type = "text/html".to_string();
            FRONTEND_DIR.get_file("index.html").unwrap()
        }
        Some(file) => file,
    };

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            HeaderValue::from_str(&mime_type).unwrap(),
        )
        .body(Body::from(file.contents()))
        .unwrap())
}

/// Serve all other static files of the frontend.
///
/// Returns [`ApiError::PathNotFound`] in case a path does not exist.
pub async fn backend_static_files(
    path: Option<Path<String>>,
) -> Result<impl IntoResponse, ApiError> {
    // Extract path or default to empty string for root route
    let path_str = path.map(|Path(p)| p).unwrap_or_default();

    // Remove the `/static/` prefix.
    let path = path_str.trim_start_matches("/static/");

    let mime_type = mime_guess::from_path(path).first_or_text_plain();
    match super::STATIC_DIR.get_file(path) {
        None => Err(ApiError::PathNotFound { path: path.into() }),
        Some(file) => Ok(Response::builder()
            .status(StatusCode::OK)
            .header(
                header::CONTENT_TYPE,
                HeaderValue::from_str(mime_type.as_ref()).unwrap(),
            )
            .body(Body::from(file.contents()))
            .unwrap()),
    }
}
