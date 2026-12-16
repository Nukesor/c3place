use std::sync::Arc;

use axum::{extract::FromRequestParts, http::request::Parts};

use crate::{
    route_prelude::ApiError,
    state::{AppState, RenderedImages},
};

/// Extractor for getting the global [`VerifyingKey`] in a request
impl FromRequestParts<AppState> for Arc<RenderedImages> {
    type Rejection = ApiError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(state.rendered_images.clone())
    }
}
