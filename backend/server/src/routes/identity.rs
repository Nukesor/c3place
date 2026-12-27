use api_types::RegisterIdentity;
use c3place_db::{DbClient, models};
use sea_orm::ActiveValue;
use shared::identity::{VerifyingKey, signature_from_base64, verify_identity};

use crate::{extractors::IDENTITY_COOKIE, log_prelude::*, route_prelude::*};

/// How long the identity cookie is kept by the browser in seconds.
///
/// Browser websockets can only authenticate via the cookie, so it must to outlive the browser
/// session. Since the project only lives for a vew days, we go for 20 days.
const IDENTITY_COOKIE_MAX_AGE: u64 = 60 * 60 * 24 * 20;

/// Register a new identity.
///
/// Once registered, this identity can be used to set pixels on the canvas.
/// The uuid is both, your password and your username. Don't lose it.
///
/// We send both a api token, and set a cookie.
/// The cookie is necessary, as webhook route authorization doesn't accept headers.
#[utoipa::path(
    post,
    path = "/api/identity",
    tag = "identities",
    request_body = RegisterIdentity,
    responses(
        (status = 200, description = "Identity successfully registered", headers(
            ("Set-Cookie" = String, description = "Identity cookie for requests"),
        )),
        (status = 400, description = "Malformed identity signature", body = ErrorResponse),
        (status = 401, description = "The identity is banned", body = ErrorResponse),
        (status = 403, description = "Invalid identity signature", body = ErrorResponse),
    )
)]
pub async fn register_identity(
    db: DbClient,
    verifier: VerifyingKey,
    Json(payload): Json<RegisterIdentity>,
) -> Result<[(String, String); 1], ApiError> {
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

    let cookie_header = (
        "Set-Cookie".to_string(),
        format!(
            "{IDENTITY_COOKIE}={}; Path=/; Max-Age={IDENTITY_COOKIE_MAX_AGE}; HttpOnly; \
             SameSite=Strict",
            payload.uuid
        ),
    );

    // Don't attempt to re-register if it's already registered.
    if let Some(identity) = db.find_identity(payload.uuid).await? {
        if identity.banned {
            return Err(ApiError::Unauthorized {
                message: format!("Identity {} is banned", identity.number_id),
                redirect_url: None,
            });
        }
        return Ok([cookie_header]);
    }

    // Create a new registered identity.
    let identity = models::identity::ActiveModel {
        id: ActiveValue::Set(payload.uuid),
        ..Default::default()
    };
    let inserted_identity = db.create_identity(identity).await?;

    db.commit().await?;

    info!("Registered new identity '{}'", inserted_identity.id);

    Ok([cookie_header])
}
