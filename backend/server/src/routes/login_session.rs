use c3place_db::{DbClient, models};

use crate::{
    api::{CreateLoginSession, LoginSession},
    extractors::user::SESSION_COOKIE,
    log_prelude::*,
    password::verify_password,
    route_prelude::*,
};

/// Attempt to login with a username and password.
///
/// This endpoint responds with:
///
/// - A `Set-Cookie` header with an `HttpOnly` session cookie.
/// - An `Authorization: Bearer <token>` header.
/// - A JSON body containing the session info.
///
/// Both the cookie and the header contain the same session token.
#[utoipa::path(
    post,
    path = "/api/v1/login",
    tag = "login",
    request_body = CreateLoginSession,
    responses(
        (status = 201, description = "Login session created successfully", body = LoginSession, headers(
            ("Authorization" = String, description = "Bearer token for authentication"),
            ("Set-Cookie" = String, description = "Session cookie for browser-initiated requests"),
        )),
        (status = 401, description = "The credentials were invalid"),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn login(
    db: DbClient,
    Json(payload): Json<CreateLoginSession>,
) -> Result<(StatusCode, [(String, String); 2], Json<LoginSession>), ApiError> {
    let user = db.get_user_by_username(&payload.identifier).await?;
    verify_password(&payload.password, &user.password_hash)?;

    let login_session = models::login_session::ActiveModel {
        user_id: sea_orm::ActiveValue::Set(user.id),
        ..Default::default()
    };

    let inserted_login_session = db.create_login_session(login_session).await?;
    db.commit().await?;

    info!(
        "Created new login_session for user {}",
        inserted_login_session.user_id
    );

    let session_id = inserted_login_session.id;

    let auth_header = ("Authorization".to_string(), format!("Bearer {session_id}"));

    let cookie_header = (
        "Set-Cookie".to_string(),
        format!("{SESSION_COOKIE}={session_id}; HttpOnly; SameSite=Strict; Path=/api"),
    );

    Ok((
        StatusCode::CREATED,
        [auth_header, cookie_header],
        Json(inserted_login_session.into()),
    ))
}
