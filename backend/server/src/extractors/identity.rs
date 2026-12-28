use axum::{extract::FromRequestParts, http::request::Parts};
use axum_extra::{
    TypedHeader,
    extract::CookieJar,
    headers::{Authorization, authorization::Bearer},
};
use c3place_db::{DbClient, models};
use sea_orm::TransactionTrait;
use shared::identity::VerifyingKey;
use uuid::Uuid;

use crate::{
    route_prelude::ApiError,
    state::{AppState, IdentityCache},
};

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

/// Extractor for getting the identity cache
impl FromRequestParts<AppState> for IdentityCache {
    type Rejection = ApiError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(state.identity_cache.clone())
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
        let mut identity_id = identity_from_auth_header(parts, state).await?;
        if identity_id.is_none() {
            identity_id = uuid_from_cookie(parts, IDENTITY_COOKIE)?;
        }

        let Some(identity_id) = identity_id else {
            return Err(ApiError::Unauthorized {
                message: "Missing Authorization header or identity cookie".to_string(),
                redirect_url: Some("/".to_string()),
            });
        };

        // Handle cached identities early on.
        if let Some(identity) = state.identity_cache.get(&identity_id).await {
            if identity.banned {
                return Err(ApiError::Unauthorized {
                    message: "Identity is banned".to_string(),
                    redirect_url: Some("/".to_string()),
                });
            }

            return Ok(identity);
        }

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

        // Cache the identity for the next time around
        state
            .identity_cache
            .insert(identity_id, identity.clone())
            .await;

        reject_banned(&identity)?;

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
        let mut identity_id = identity_from_auth_header(parts, state).await?;
        if identity_id.is_none() {
            identity_id = uuid_from_cookie(parts, IDENTITY_COOKIE)?;
        }

        let Some(identity_id) = identity_id else {
            return Ok(None);
        };

        // Handle cached identities early on.
        if let Some(identity) = state.identity_cache.get(&identity_id).await {
            if identity.banned {
                return Err(ApiError::Unauthorized {
                    message: "Identity is banned".to_string(),
                    redirect_url: Some("/".to_string()),
                });
            }

            return Ok(Some(identity));
        }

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

        // Cache the identity for the next time around
        state
            .identity_cache
            .insert(identity_id, identity.clone())
            .await;

        reject_banned(&identity)?;

        Ok(Some(identity))
    }
}

/// Reject banned identities as unauthorized.
fn reject_banned(identity: &models::identity::Model) -> Result<(), ApiError> {
    if identity.banned {
        return Err(ApiError::Unauthorized {
            message: format!("Identity {} is banned", identity.number_id),
            redirect_url: Some("/".to_string()),
        });
    }

    Ok(())
}

///  Try to extract a session UUID from the `Authorization: Bearer ...` header.
async fn identity_from_auth_header(
    parts: &mut Parts,
    state: &AppState,
) -> Result<Option<Uuid>, ApiError> {
    let header: TypedHeader<Authorization<Bearer>> =
        match TypedHeader::from_request_parts(parts, state).await {
            Ok(header) => header,
            Err(_) => return Ok(None),
        };

    let uuid = Uuid::parse_str(header.token()).map_err(|_| ApiError::Unauthorized {
        message: "Invalid identity token format".to_string(),
        redirect_url: Some("/".to_string()),
    })?;

    Ok(Some(uuid))
}

/// Try to extract a UUID from the cookie with the given name.
fn uuid_from_cookie(parts: &Parts, cookie_name: &str) -> Result<Option<Uuid>, ApiError> {
    let cookie_jar = CookieJar::from_headers(&parts.headers);

    let Some(token) = cookie_jar.get(cookie_name) else {
        return Ok(None);
    };

    let uuid = Uuid::parse_str(token.value()).map_err(|_| ApiError::Unauthorized {
        message: "Invalid identity cookie format".to_string(),
        redirect_url: Some("/".to_string()),
    })?;

    Ok(Some(uuid))
}
