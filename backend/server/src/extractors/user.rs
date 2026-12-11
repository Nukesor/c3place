use axum::{
    extract::FromRequestParts,
    http::{HeaderValue, request::Parts},
};
use c3place_db::{DbClient, models};
use sea_orm::TransactionTrait;
use uuid::Uuid;

use crate::{api::error::ApiError, state::AppState};

/// The name of the session cookie that's set at login and read by the auth extractor.
///
/// Used as a fallback when the `Authorization` header is absent.
pub(crate) const SESSION_COOKIE: &str = "c3place_session";

/// Extractor for getting the current authenticated user.
///
/// Authentication is attempted from:
///
/// - `Authorization: Bearer <session_id>` header.
/// - `c3place_session` cookie
///
/// If neither source provides a valid session the request is rejected with 401.
impl FromRequestParts<AppState> for models::user::Model {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Try the Authorization header first, then fall back to the session cookie.
        let session_id = session_from_auth_header(parts).or_else(|_| session_from_cookie(parts))?;

        // Look up the user via the session.
        let tx = state.db.begin().await.map_err(|_| ApiError::Unauthorized {
            message: "Failed to begin database transaction".to_string(),
            redirect_url: Some("/".to_string()),
        })?;
        let db = DbClient { tx };
        let user =
            db.get_user_by_session(session_id)
                .await
                .map_err(|_| ApiError::Unauthorized {
                    message: "Invalid or expired session".to_string(),
                    redirect_url: Some("/".to_string()),
                })?;

        Ok(user)
    }
}

/// Try to extract a session UUID from the `Authorization: Bearer ...` header.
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

/// Try to extract a session UUID from the `c3place_session` cookie.
fn session_from_cookie(parts: &Parts) -> Result<Uuid, ApiError> {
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
            (name == SESSION_COOKIE).then(|| value.to_string())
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
