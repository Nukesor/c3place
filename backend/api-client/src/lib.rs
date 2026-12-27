pub use api_types as types;
use bytes::Bytes;
pub use error::{ApiError, ApiResult};
use reqwest::{
    Client,
    header::{HeaderMap, HeaderValue},
};

mod error;
mod group;
mod identity;
mod image;
mod info;
pub mod pixel;

/// HTTP client for communicating with the backend API.
#[derive(Clone)]
pub struct ApiClient {
    client: Client,
    base_url: String,
}

impl ApiClient {
    /// Create a new API client.
    ///
    /// The base URL must be specified when creating the client, so that the client can be used in
    /// different environments.
    pub fn new(base_url: String, auth_token: Option<String>) -> Self {
        // Set the auth token for all requests of this client.
        let mut headers = HeaderMap::new();
        if let Some(token) = auth_token {
            headers.insert(
                "Authorization",
                HeaderValue::from_str(&format!("Bearer {token}"))
                    .expect("Failed to create auth header"),
            );
        }

        let builder = Client::builder().default_headers(headers);
        // The browser picks the HTTP version itself on wasm, so reqwest has no such option there.
        #[cfg(not(target_arch = "wasm32"))]
        let builder = builder.http1_only();

        let client = builder.build().expect("Failed to build ApiClient");

        Self { client, base_url }
    }

    /// Get the base URL for API requests.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Get the underlying reqwest client.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Build a GET request.
    pub fn get(&self, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{}{}", self.base_url, path);
        self.client.get(&url)
    }

    /// Build a POST request.
    pub fn post(&self, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{}{}", self.base_url, path);
        self.client.post(&url)
    }

    /// Build a PUT request.
    pub fn put(&self, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{}{}", self.base_url, path);
        self.client.put(&url)
    }

    /// Build a PATCH request.
    pub fn patch(&self, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{}{}", self.base_url, path);
        self.client.patch(&url)
    }

    /// Build a DELETE request.
    pub fn delete(&self, path: &str) -> reqwest::RequestBuilder {
        let url = format!("{}{}", self.base_url, path);
        self.client.delete(&url)
    }

    /// Send a request and deserialize the JSON body on success.
    ///
    /// On a non-2xx response, the body is parsed as [`api_types::ErrorResponse`]
    /// to extract the human-readable message. If parsing that fails, a generic status-based
    /// fallback message is used.
    pub async fn execute_json<T: serde::de::DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
    ) -> ApiResult<T> {
        let response = request
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        let status = response.status();

        if status.is_success() {
            response
                .json::<T>()
                .await
                .map_err(|e| ApiError::Decode(e.to_string()))
        } else {
            Err(ApiError::Status {
                status,
                message: extract_error_message(response, status).await,
            })
        }
    }

    /// Same as [`Self::execute`] but for endpoints that return [Bytes].
    pub async fn execute_bytes(&self, request: reqwest::RequestBuilder) -> ApiResult<Bytes> {
        let response = request
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        let status = response.status();

        if status.is_success() {
            response
                .bytes()
                .await
                .map_err(|e| ApiError::Decode(e.to_string()))
        } else {
            Err(ApiError::Status {
                status,
                message: extract_error_message(response, status).await,
            })
        }
    }

    /// Same as [`Self::execute`] but for endpoints with no body on success.
    pub async fn execute_empty(&self, request: reqwest::RequestBuilder) -> ApiResult<()> {
        let response = request
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        let status = response.status();

        if status.is_success() {
            Ok(())
        } else {
            Err(ApiError::Status {
                status,
                message: extract_error_message(response, status).await,
            })
        }
    }
}

/// Pull the human-readable error message out of a non-success response.
///
/// Falls back to a status-based message if the body isn't a valid `ErrorResponse`.
async fn extract_error_message(response: reqwest::Response, status: reqwest::StatusCode) -> String {
    response
        .json::<api_types::ErrorResponse>()
        .await
        .map(|e| e.message)
        .unwrap_or_else(|_| format!("Request failed with status {status}"))
}
