use axum::http::request::Parts;
use uuid::Uuid;

use crate::api::error::ApiError;

///
/// Database connection/transaction handling
mod db;
/// Group authentication and extraction.
mod group;
/// Identity verification
mod identity;
/// Image serving state
mod image;

pub use db::Tx;
pub use group::GROUP_SESSION_COOKIE;

/// Try to extract a session UUID from the [`GROUP_SESSION_COOKIE`] cookie.
fn session_from_cookie(parts: &Parts, cookie_name: &str) -> Result<Uuid, ApiError> {
    let cookie_header = parts
        .headers
        .get("Cookie")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::Unauthorized {
            message: "Missing Authorization header or session cookie".to_string(),
            redirect_url: Some("/".to_string()),
        })?;

    // Manually parse the Cookie header.
    let token = cookie_header
        .split(';')
        .filter_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            (name == cookie_name).then(|| value.to_string())
        })
        .next()
        .ok_or_else(|| ApiError::Unauthorized {
            message: "Missing session cookie".to_string(),
            redirect_url: Some("/".to_string()),
        })?;

    Uuid::parse_str(&token).map_err(|_| ApiError::Unauthorized {
        message: "Invalid session cookie format".to_string(),
        redirect_url: Some("/".to_string()),
    })
}
