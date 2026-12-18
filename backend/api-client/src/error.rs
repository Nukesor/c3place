use std::fmt::{Display, Formatter};

use reqwest::StatusCode;

/// Convenience alias used across the api-client.
pub type ApiResult<T> = Result<T, ApiError>;

/// Unified error type for all API operations.
#[derive(Clone, Debug)]
pub enum ApiError {
    /// The server responded with a non-success status.
    Status {
        /// The HTTP status code returned by the server.
        status: StatusCode,
        /// The error message
        message: String,
    },
    /// A transport-level error
    Network(String),
    /// A deserialization/decoding error.
    Decode(String),
    /// The server reported an error on a websocket connection.
    Socket {
        /// The error message
        message: String,
        /// The underlying error on the server side.
        source_error: String,
    },
}

impl ApiError {
    /// HTTP status code, if this is a `Status` error.
    pub fn status(&self) -> Option<StatusCode> {
        if let ApiError::Status { status, .. } = self {
            Some(*status)
        } else {
            None
        }
    }

    /// Whether the error is a HTTP error and matches the given code.
    pub fn is_status(&self, code: StatusCode) -> bool {
        self.status() == Some(code)
    }

    pub fn is_unauthorized(&self) -> bool {
        self.is_status(StatusCode::UNAUTHORIZED)
    }

    pub fn is_forbidden(&self) -> bool {
        self.is_status(StatusCode::FORBIDDEN)
    }

    pub fn is_not_found(&self) -> bool {
        self.is_status(StatusCode::NOT_FOUND)
    }

    pub fn is_conflict(&self) -> bool {
        self.is_status(StatusCode::CONFLICT)
    }

    pub fn is_bad_request(&self) -> bool {
        self.is_status(StatusCode::BAD_REQUEST)
    }

    pub fn is_network(&self) -> bool {
        matches!(self, ApiError::Network(_))
    }
}

impl Display for ApiError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Status { message, .. } => write!(f, "{message}"),
            ApiError::Network(msg) => write!(f, "Network error: {msg}"),
            ApiError::Decode(msg) => write!(f, "Failed to decode response: {msg}"),
            ApiError::Socket {
                message,
                source_error,
            } => write!(f, "{message}: {source_error}"),
        }
    }
}

impl std::error::Error for ApiError {}
