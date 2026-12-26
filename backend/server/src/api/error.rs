pub use api_types::ErrorResponse;
use axum::{
    Json,
    response::{IntoResponse, Response},
};
use axum_extra::TypedHeader;
use http::{HeaderValue, StatusCode};
use sea_orm::{RuntimeErr, SqlxError};

use crate::log_prelude::*;

/// The error enum that represents all possible errors
#[derive(Clone, Debug, thiserror::Error)]
pub enum ApiError {
    #[error("Unknown error:\n{message}")]
    Unknown {
        /// An unknown generic error happened
        message: String,
    },
    #[error("Entity of type {name} not found")]
    EntityNotFound {
        /// The entity type that wasn't found.
        name: String,
    },
    #[error("Path '{path}' does not exist:")]
    PathNotFound {
        /// The path that wasn't found.
        path: String,
    },
    #[error("Flloor '{floor}' does not exist:")]
    FloorNotFound {
        /// The requested floor that does not exist.
        floor: usize,
    },
    #[error("Unauthorized access")]
    Unauthorized {
        /// Context message for internal logging
        message: String,
        /// Optional redirect URL for unauthorized access
        redirect_url: Option<String>,
    },
    #[error("Forbidden access")]
    Forbidden {
        /// Context message
        message: String,
    },

    #[error("Bad request: {message}")]
    BadRequest {
        /// Description of why the request is invalid.
        message: String,
    },

    #[error("Conflict: {message}")]
    Conflict {
        /// Description of the conflict.
        message: String,
    },

    #[error("Unhandled SeaORM error: {message}")]
    SeaORM { message: String },
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            ApiError::Unknown { message } => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse::new(message)),
            )
                .into_response(),
            ApiError::EntityNotFound { name } => {
                (StatusCode::NOT_FOUND, Json(ErrorResponse::new(name))).into_response()
            }
            ApiError::PathNotFound { path } => (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse::new(format!("Path '{path}' does not exist"))),
            )
                .into_response(),
            ApiError::FloorNotFound { floor } => (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse::new(format!(
                    "Floor '{floor}' does not exist"
                ))),
            )
                .into_response(),
            ApiError::Unauthorized {
                message,
                redirect_url,
            } => {
                // Log the internal message for debugging
                warn!("Unauthorized access: {}", message);

                let mut response = (
                    StatusCode::UNAUTHORIZED,
                    Json(ErrorResponse::new("Unauthorized access".to_string())),
                )
                    .into_response();

                if let Some(url) = redirect_url {
                    response.headers_mut().insert(
                        "Location",
                        url.parse().unwrap_or_else(|_| "/".parse().unwrap()),
                    );
                    response.headers_mut().insert(
                        "Set-Cookie",
                        HeaderValue::from_static(
                            "identity_cookie=; Path=/; Max-Age=0; HttpOnly; SameSite=Strict",
                        ),
                    );
                }

                response
            }
            ApiError::Forbidden { message } => {
                (StatusCode::FORBIDDEN, Json(ErrorResponse::new(message))).into_response()
            }
            ApiError::BadRequest { message } => {
                (StatusCode::BAD_REQUEST, Json(ErrorResponse::new(message))).into_response()
            }
            ApiError::SeaORM { message } => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse::new(message)),
            )
                .into_response(),
            ApiError::Conflict { message } => {
                (StatusCode::CONFLICT, Json(ErrorResponse::new(message))).into_response()
            }
        }
    }
}

/// Converts an unhandled eyre error into an `ApiError`.
impl From<color_eyre::eyre::Error> for ApiError {
    fn from(value: color_eyre::eyre::Error) -> Self {
        error!("Got unexpected application error: {value}");

        // For integration-test, forward the original full error message so that test assertions can
        // inspect it. In all other prod builds, a generic message is returned to avoid leaking
        // internal details.
        #[cfg(feature = "integration-test")]
        {
            ApiError::Unknown {
                message: value.to_string(),
            }
        }
        #[cfg(not(feature = "integration-test"))]
        {
            ApiError::Unknown {
                message: "Unknown application error".to_string(),
            }
        }
    }
}

impl From<sea_orm::DbErr> for ApiError {
    fn from(value: sea_orm::DbErr) -> Self {
        // SQLx sub-error type handling
        fn sqlx_error(error: &SqlxError) -> ApiError {
            match error {
                SqlxError::Database(database_error) => {
                    if database_error.is_unique_violation() {
                        ApiError::Conflict {
                            message: "Relation already exists (SQLx DatabaseError)".into(),
                        }
                    } else {
                        #[cfg(feature = "integration-test")]
                        {
                            ApiError::Unknown {
                                message: database_error.to_string(),
                            }
                        }
                        #[cfg(not(feature = "integration-test"))]
                        {
                            ApiError::Unknown {
                                message: "Unknown database error".to_string(),
                            }
                        }
                    }
                }
                SqlxError::Configuration(_)
                | SqlxError::Io(_)
                | SqlxError::Tls(_)
                | SqlxError::Protocol(_)
                | SqlxError::RowNotFound
                | SqlxError::TypeNotFound { .. }
                | SqlxError::ColumnIndexOutOfBounds { .. }
                | SqlxError::ColumnNotFound(_)
                | SqlxError::ColumnDecode { .. }
                | SqlxError::Encode(_)
                | SqlxError::Decode(_)
                | SqlxError::AnyDriverError(_)
                | SqlxError::PoolTimedOut
                | SqlxError::PoolClosed
                | SqlxError::WorkerCrashed
                | SqlxError::BeginFailed
                | SqlxError::InvalidSavePointStatement
                | SqlxError::InvalidArgument(_)
                | SqlxError::Migrate(_) => {
                    // Log the error
                    error!("Got unexpected database error: {error}");

                    // Return a the real error in dev/integration testing environments
                    #[cfg(feature = "integration-test")]
                    {
                        ApiError::Unknown {
                            message: error.to_string(),
                        }
                    }
                    #[cfg(not(feature = "integration-test"))]
                    {
                        ApiError::Unknown {
                            message: "Unknown database error".to_string(),
                        }
                    }
                }
                _ => unreachable!("This shouldn't happen"),
            }
        }

        match value {
            sea_orm::DbErr::Exec(runtime_err) | sea_orm::DbErr::Query(runtime_err) => {
                match runtime_err {
                    RuntimeErr::SqlxError(error) => sqlx_error(&error),
                    RuntimeErr::Internal(message) => {
                        // Log the error
                        error!("Got unexpected internal database error: {message}");

                        // Return a the real error in dev/integration testing environments
                        #[cfg(feature = "integration-test")]
                        {
                            ApiError::Unknown { message }
                        }
                        #[cfg(not(feature = "integration-test"))]
                        {
                            ApiError::Unknown {
                                message: "Unknown database error".to_string(),
                            }
                        }
                    }
                }
            }
            sea_orm::DbErr::RecordNotFound(name) => ApiError::EntityNotFound { name },
            // None of the records are inserted, that probably means all of them conflict with
            // existing records in the table
            sea_orm::DbErr::RecordNotInserted => ApiError::Conflict {
                message: "Record was not inserted".to_string(),
            },
            // None of the records are updated, which means a WHERE condition has no matches. Maybe
            // the table is empty or the record does not exist.
            sea_orm::DbErr::RecordNotUpdated => ApiError::Conflict {
                message: "No Records were inserted".to_string(),
            },
            // All remaining errors are unexpected. For some reason, `DbErr` is #[non_exhaustive],
            // which is why we need a wildcard arm over here.
            _ => {
                // Log the error
                error!("Got unexpected database error: {value}");

                // Return a the real error in dev/integration testing environments
                #[cfg(feature = "integration-test")]
                {
                    ApiError::Unknown {
                        message: value.to_string(),
                    }
                }
                #[cfg(not(feature = "integration-test"))]
                {
                    ApiError::Unknown {
                        message: "Unknown database error".to_string(),
                    }
                }
            }
        }
    }
}
