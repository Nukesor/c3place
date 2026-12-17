use axum::{extract::FromRequestParts, http::request::Parts};
use c3place_db::{DbClient, models};
use sea_orm::TransactionTrait;

use crate::{api::error::ApiError, extractors::session_from_cookie, state::AppState};

/// The name of the session cookie that's set at login and read by the auth extractor.
pub const GROUP_SESSION_COOKIE: &str = "c3place_group_session";

/// Extractor for the group the current request is logged in as.
///
/// Authentication is attempted from the [`GROUP_SESSION_COOKIE`] cookie.
///
/// If no valid session exists, the request is rejected with 401.
impl FromRequestParts<AppState> for models::group::Model {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Old logic: Try the Authorization header first, then fall back to the session cookie.
        // let session_id = session_from_auth_header(parts).or_else(|_|
        // session_from_cookie(parts))?;
        let session_id = session_from_cookie(parts, GROUP_SESSION_COOKIE)?;

        // Look up the group via the session.
        let tx = state.db.begin().await.map_err(|_| ApiError::Unauthorized {
            message: "Failed to begin database transaction".to_string(),
            redirect_url: Some("/".to_string()),
        })?;
        let db = DbClient { tx };
        let group =
            db.get_group_by_session(session_id)
                .await
                .map_err(|_| ApiError::Unauthorized {
                    message: "Invalid or expired session".to_string(),
                    redirect_url: Some("/".to_string()),
                })?;

        Ok(group)
    }
}
