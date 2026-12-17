use api_types::RegisterIdentity;
use c3place_db::{DbClient, models};
use sea_orm::ActiveValue;
use shared::identity::{VerifyingKey, signature_from_base64, verify_identity};

use crate::{log_prelude::*, route_prelude::*};

/// Register a new identity.
///
/// Once registered, this identity can be used to set pixels on the canvas.
/// The uuid is both, your password and your username. Don't lose it.
#[utoipa::path(
    post,
    path = "/api/identity",
    tag = "identities",
    request_body = RegisterIdentity,
    responses(
        (status = 200, description = "Identity successfully registered"),
        (status = 400, description = "Malformed identity signature", body = ErrorResponse),
        (status = 403, description = "Invalid identity signature", body = ErrorResponse),
        (status = 409, description = "Identity is already registered", body = ErrorResponse),
    )
)]
pub async fn register_identity(
    db: DbClient,
    verifier: VerifyingKey,
    Json(payload): Json<RegisterIdentity>,
) -> Result<(), ApiError> {
    let Ok(signature) = signature_from_base64(&payload.signature) else {
        return Err(ApiError::BadRequest {
            message: "Invalid signature base64 encoding.".into(),
        });
    };

    if !verify_identity(verifier, payload.uuid, &signature) {
        return Err(ApiError::Forbidden {
            message: "Invalid signature.".into(),
        });
    }

    // Don't attempt to re-register if it's already registered.
    if db.find_identity(payload.uuid).await?.is_some() {
        return Ok(());
    }

    // Create a new registered identity.
    let identity = models::identity::ActiveModel {
        id: ActiveValue::Set(payload.uuid),
        ..Default::default()
    };
    let inserted_identity = db.create_identity(identity).await?;

    db.commit().await?;

    info!("Registered new identity '{}'", inserted_identity.id);

    Ok(())
}
