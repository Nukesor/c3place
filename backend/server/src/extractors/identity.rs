use axum::{extract::FromRequestParts, http::request::Parts};
use c3place_db::{DbClient, models};
use http::HeaderValue;
use sea_orm::TransactionTrait;
use shared::identity::VerifyingKey;
use uuid::Uuid;

use crate::{extractors::session_from_cookie, route_prelude::ApiError, state::AppState};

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

const IDENTITY_SESSION_COOKIE: &str = "identity_cookie";

/// Extractor for the group the current request is logged in as.
///
/// Authentication is attempted from the [`IDENTITY_SESSION_COOKIE`] cookie.
///
/// If no valid session exists, the request is rejected with 401.
impl FromRequestParts<AppState> for models::identity::Model {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Try the Authorization header first, then fall back to the session cookie.
        let identity = session_from_auth_header(parts)
            .or_else(|_| session_from_cookie(parts, IDENTITY_SESSION_COOKIE))?;

        // Look up the group via the session.
        let tx = state.db.begin().await.map_err(|_| ApiError::Unauthorized {
            message: "Failed to begin database transaction".to_string(),
            redirect_url: Some("/".to_string()),
        })?;

        let db = DbClient { tx };

        let identity = db
            .get_identity(identity)
            .await
            .map_err(|_| ApiError::Unauthorized {
                message: "Invalid or expired session".to_string(),
                redirect_url: Some("/".to_string()),
            })?;

        Ok(identity)
    }
}
///  Try to extract a session UUID from the `Authorization: Bearer ...` header.
fn session_from_auth_header(parts: &Parts) -> Result<Uuid, ApiError> {
    let header = parts
        .headers
        .get("Authorization")
        .ok_or_else(|| ApiError::Unauthorized {
            message: "Missing Authorization header".to_string(),
            redirect_url: Some("/".to_string()),
        })?;

    let token = parse_bearer_token(header)?;

    Uuid::parse_str(&token).map_err(|_| ApiError::Unauthorized {
        message: "Invalid session token format".to_string(),
        redirect_url: Some("/".to_string()),
    })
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
