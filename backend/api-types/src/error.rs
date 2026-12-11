use serde::{Deserialize, Serialize};

/// This struct is used to represent **any** generic error response payload.
///
/// It's generally created via the `ApiError::into_response` function and shouldn't be used
/// directly.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ErrorResponse {
    /// The cause for the error.
    pub message: String,
}

impl ErrorResponse {
    pub fn new(message: String) -> Self {
        ErrorResponse { message }
    }
}
