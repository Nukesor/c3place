//! This module contains various user-related routes.
//!
//! These routes take care of creating, getting and manipulating the user entity.

use api_types::RegisterIdentity;
use c3place_db::{DbClient, models};
use sea_orm::{
    ActiveValue::{self, Set},
    IntoActiveModel,
};
use shared::identity::{VerifyingKey, signature_from_base64, verify_identity};

use crate::{
    api::{ChangePassword, CreateUser, UpdateUserProfile, User},
    log_prelude::*,
    password::{hash_password, verify_password},
    route_prelude::*,
};

/// Create a new user
#[utoipa::path(
    post,
    path = "/api/users",
    tag = "users",
    request_body = CreateUser,
    responses(
        (status = 201, description = "User created successfully", body = User),
        (status = 400, description = "Malformed identity signature", body = ErrorResponse),
        (status = 403, description = "Invalid identity signature", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn user_create(
    db: DbClient,
    verifier: VerifyingKey,
    Json(payload): Json<CreateUser>,
) -> Result<(StatusCode, Json<User>), ApiError> {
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

    let password_hash = hash_password(&payload.password)?;

    let user = models::user::ActiveModel {
        username: ActiveValue::Set(payload.username),
        password_hash: ActiveValue::Set(password_hash),
        ..Default::default()
    };
    let inserted_user = db.create_user(user).await?;

    let identity = models::identity::ActiveModel {
        id: ActiveValue::Set(payload.uuid),
        user_id: ActiveValue::Set(inserted_user.id),
    };
    let _inserted_identity = db.create_identity(identity).await?;

    db.commit().await?;

    info!("Created new user: {:?}", inserted_user.username);
    Ok((StatusCode::CREATED, Json(inserted_user.into())))
}

/// Register a new identity to the current user.
#[utoipa::path(
    post,
    path = "/api/users/identity",
    tag = "users",
    request_body = RegisterIdentity,
    responses(
        (status = 200, description = "Identity successfully registered"),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 409, description = "Identity is already registered", body = ErrorResponse),
    )
)]
pub async fn register_identity(
    user: models::user::Model,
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

    let identity = models::identity::ActiveModel {
        id: ActiveValue::Set(payload.uuid),
        user_id: ActiveValue::Set(user.id),
    };
    let inserted_identity = db.create_identity(identity).await?;

    db.commit().await?;

    info!(
        "User '{}' ({}) registered new identity '{}'",
        user.username, user.id, inserted_identity.id
    );

    Ok(())
}

/// Get a list of all users.
#[utoipa::path(
    get,
    path = "/api/users",
    tag = "users",
    responses(
        (status = 200, description = "List of users retrieved successfully", body = [User]),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn user_list(
    user: models::user::Model,
    db: DbClient,
) -> Result<Json<Vec<User>>, ApiError> {
    if !user.is_admin {
        return Err(ApiError::Forbidden {
            message: "Only admins may list users.".into(),
        });
    }

    let users = db.list_users().await?;

    info!("Listed all user items");
    let user_responses: Vec<User> = users.into_iter().map(User::from).collect();
    Ok(Json(user_responses))
}

/// Get a given user by ID.
#[utoipa::path(
    get,
    path = "/api/users/{id}",
    tag = "users",
    params(
        ("id" = Uuid, Path, description = "User ID to retrieve")
    ),
    responses(
        (status = 200, description = "User retrieved successfully", body = User),
        (status = 404, description = "User not found", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn user_get(
    user: models::user::Model,
    db: DbClient,
    Path(id): Path<Uuid>,
) -> Result<Json<User>, ApiError> {
    if !user.is_admin {
        return Err(ApiError::Forbidden {
            message: "Only admins may view users.".into(),
        });
    }
    let user = db.get_user(id).await?;

    Ok(Json(user.into()))
}

/// Get the currently logged in user.
#[utoipa::path(
    get,
    path = "/api/users/me",
    tag = "users",
    responses(
        (status = 200, description = "Current user retrieved successfully", body = User),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn user_current(user: models::user::Model) -> Result<Json<User>, ApiError> {
    Ok(Json(user.into()))
}

/// Update the current user's profile.
#[utoipa::path(
    patch,
    path = "/api/users/me",
    tag = "users",
    request_body = UpdateUserProfile,
    responses(
        (status = 200, description = "Profile updated successfully", body = User),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 409, description = "Username already taken", body = ErrorResponse),
    )
)]
pub async fn user_update_profile(
    user: models::user::Model,
    db: DbClient,
    Json(payload): Json<UpdateUserProfile>,
) -> Result<Json<User>, ApiError> {
    if payload.username.is_none() {
        return Err(ApiError::BadRequest {
            message: "A username must be provided".to_string(),
        });
    }

    let mut update = user.into_active_model();

    if let Some(username) = &payload.username {
        let trimmed = username.trim().to_string();
        if trimmed.is_empty() {
            return Err(ApiError::BadRequest {
                message: "Username must not be empty".to_string(),
            });
        }
        update.username = Set(trimmed);
    }

    let updated = db.update_user(update).await.map_err(|e| {
        // Unique constraint violation -> 409
        if let ApiError::Conflict { .. } = ApiError::from(e.clone()) {
            return ApiError::Conflict {
                message: "Username is already taken".to_string(),
            };
        }
        ApiError::from(e)
    })?;

    db.commit().await?;

    info!("User '{}' updated their profile", updated.username);
    Ok(Json(updated.into()))
}

/// Change the current user's password.
#[utoipa::path(
    post,
    path = "/api/users/me/password",
    tag = "users",
    request_body = ChangePassword,
    responses(
        (status = 200, description = "Password changed successfully"),
        (status = 401, description = "Current password is incorrect", body = ErrorResponse),
        (status = 400, description = "Invalid new password", body = ErrorResponse)
    )
)]
pub async fn user_change_password(
    user: models::user::Model,
    db: DbClient,
    Json(payload): Json<ChangePassword>,
) -> Result<StatusCode, ApiError> {
    verify_password(&payload.current_password, &user.password_hash)?;

    let trimmed = payload.new_password.trim();
    if trimmed.len() < 8 {
        return Err(ApiError::BadRequest {
            message: "New password must be at least 8 characters".to_string(),
        });
    }

    let new_hash = hash_password(trimmed)?;
    let mut update = user.into_active_model();
    update.password_hash = Set(new_hash);

    let updated = db.update_user(update).await?;
    db.commit().await?;

    info!("User '{}' changed their password", updated.username);
    Ok(StatusCode::OK)
}
