use axum::{extract::FromRequestParts, http::request::Parts};
use sea_orm::DatabaseTransaction;
use shared::identity::VerifyingKey;

use crate::{route_prelude::ApiError, state::AppState};

pub struct Tx(pub DatabaseTransaction);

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
