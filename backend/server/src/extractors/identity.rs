use axum::{extract::FromRequestParts, http::request::Parts};
use c3place_db::{DbClient, models};
use http::HeaderValue;
use sea_orm::TransactionTrait;
use shared::identity::VerifyingKey;
use uuid::Uuid;

use crate::{route_prelude::ApiError, state::AppState};

/// Extractor for getting the global [`VerifyingKey`] in a request
impl FromRequestParts<AppState> for VerifyingKey {
    type Rejection = ApiError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(state.verifier)
    }
}

/// The name of the cookie that's used for authenticating requests.
pub const IDENTITY_COOKIE: &str = "identity_cookie";

/// Extractor for the registered identity that sent the current request.
///
/// Authentication is first attempted via the `Authorization` header and then from the
/// [`IDENTITY_COOKIE`] cookie.
///
/// If no valid session exists, the request is rejected with 401.
impl FromRequestParts<AppState> for models::identity::Model {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Try the Authorization header first, then fall back to the session cookie.
        let mut identity_id = identity_from_auth_header(parts)?;
        if identity_id.is_none() {
            identity_id = uuid_from_cookie(parts, IDENTITY_COOKIE)?;
        }

        let Some(identity_id) = identity_id else {
            return Err(ApiError::Unauthorized {
                message: "Missing Authorization header or identity cookie".to_string(),
                redirect_url: Some("/".to_string()),
            });
        };

        // Make sure the identity is registered.
        let tx = state.db.begin().await.map_err(|_| ApiError::Unauthorized {
            message: "Failed to begin database transaction".to_string(),
            redirect_url: Some("/".to_string()),
        })?;

        let db = DbClient { tx };

        let identity = db
            .get_identity(identity_id)
            .await
            .map_err(|_| ApiError::Unauthorized {
                message: "Identity is not registered".to_string(),
                redirect_url: Some("/".to_string()),
            })?;

        Ok(identity)
    }
}

/// Extractor to optional get a registered identity that sent the current request.
impl FromRequestParts<AppState> for Option<models::identity::Model> {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Try the Authorization header first, then fall back to the session cookie.
        let mut identity_id = identity_from_auth_header(parts)?;
        if identity_id.is_none() {
            identity_id = uuid_from_cookie(parts, IDENTITY_COOKIE)?;
        }

        let Some(identity_id) = identity_id else {
            return Ok(None);
        };

        // Make sure the identity is registered.
        let tx = state.db.begin().await.map_err(|_| ApiError::Unauthorized {
            message: "Failed to begin database transaction".to_string(),
            redirect_url: Some("/".to_string()),
        })?;

        let db = DbClient { tx };

        let identity = db
            .get_identity(identity_id)
            .await
            .map_err(|_| ApiError::Unauthorized {
                message: "Identity is not registered".to_string(),
                redirect_url: Some("/".to_string()),
            })?;

        Ok(Some(identity))
    }
}

///  Try to extract a session UUID from the `Authorization: Bearer ...` header.
fn identity_from_auth_header(parts: &Parts) -> Result<Option<Uuid>, ApiError> {
    let Some(header) = parts.headers.get("Authorization") else {
        return Ok(None);
    };

    let token = parse_bearer_token(header)?;
    let uuid = Uuid::parse_str(&token).map_err(|_| ApiError::Unauthorized {
        message: "Invalid identity token format".to_string(),
        redirect_url: Some("/".to_string()),
    })?;

    Ok(Some(uuid))
}

/// Helper function to parse the Bearer token from Authorization header.
fn parse_bearer_token(header_value: &HeaderValue) -> Result<String, ApiError> {
    let header_str = header_value.to_str().map_err(|_| ApiError::Unauthorized {
        message: "Invalid Authorization header format".to_string(),
        redirect_url: Some("/".to_string()),
    })?;

    let token = header_str
        .strip_prefix("Bearer ")
        .ok_or_else(|| ApiError::Unauthorized {
            message: "Authorization header must start with 'Bearer '".to_string(),
            redirect_url: Some("/".to_string()),
        })?;

    let token = token.trim();

    if token.is_empty() {
        return Err(ApiError::Unauthorized {
            message: "Got empty Bearer token".to_string(),
            redirect_url: Some("/".to_string()),
        });
    }

    Ok(token.to_string())
}

/// Try to extract a UUID from the cookie with the given name.
fn uuid_from_cookie(parts: &Parts, cookie_name: &str) -> Result<Option<Uuid>, ApiError> {
    let Some(cookie_header) = parts.headers.get("Cookie").and_then(|v| v.to_str().ok()) else {
        return Ok(None);
    };

    // Manually parse the Cookie header.
    let token = cookie_header
        .split(';')
        .filter_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            (name == cookie_name).then(|| value.to_string())
        })
        .next()
        .ok_or_else(|| ApiError::Unauthorized {
            message: "Missing identity cookie".to_string(),
            redirect_url: Some("/".to_string()),
        })?;

    let uuid = Uuid::parse_str(&token).map_err(|_| ApiError::Unauthorized {
        message: "Invalid identity cookie format".to_string(),
        redirect_url: Some("/".to_string()),
    })?;

    Ok(Some(uuid))
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn test_parse_bearer_token_success() {
        let header = HeaderValue::from_static("Bearer abc123");
        let result = parse_bearer_token(&header);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "abc123");
    }

    #[test]
    fn test_parse_bearer_token_missing_bearer() {
        let header = HeaderValue::from_static("abc123");
        let result = parse_bearer_token(&header);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_bearer_token_empty_token() {
        let header = HeaderValue::from_static("Bearer ");
        let result = parse_bearer_token(&header);
        assert!(result.is_err());
    }
}
