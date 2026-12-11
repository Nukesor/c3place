use axum::{extract::FromRequestParts, http::request::Parts};
use c3place_db::DbClient;
use sea_orm::{DatabaseTransaction, TransactionTrait};

use crate::{route_prelude::ApiError, state::AppState};

pub struct Tx(pub DatabaseTransaction);

/// Extractor for creating a database transaction.
///
/// This extractor automatically begins a new transaction from the application's database connection
/// which is then exclusively used for this particular request.
///
/// SeaORM will automatically rollback the transaction on drop, which means if the request handler
/// does not commit the transaction, it gets rolled back.
impl FromRequestParts<AppState> for DbClient {
    type Rejection = ApiError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let tx = state.db.begin().await?;

        Ok(DbClient { tx })
    }
}
