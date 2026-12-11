use axum_test::TestResponse;
use color_eyre::{Result, eyre::bail};
use http::StatusCode;
use serde_json::to_string_pretty;
use tracing::error;

/// A test helper for easier response assertions
pub struct ResponseAsserter {
    response: TestResponse,
    code: Option<StatusCode>,
    success: bool,
    failure: bool,
}

impl ResponseAsserter {
    pub fn new(response: TestResponse) -> Self {
        Self {
            response,
            code: None,
            success: false,
            failure: false,
        }
    }

    /// Expect a specific code
    pub fn code(mut self, code: u16) -> Self {
        self.code = Some(StatusCode::from_u16(code).unwrap());
        self
    }

    /// Expect a request to succeed
    pub fn success(mut self) -> Self {
        self.success = true;
        self
    }

    /// Expect a request to fail
    pub fn failure(mut self) -> Self {
        self.failure = true;
        self
    }

    /// Run the assertion logic
    ///
    /// Throws an error, if any test constraint is violated
    pub async fn assert(self) -> Result<TestResponse> {
        if let Some(code) = &self.code
            && &self.response.status_code() != code
        {
            let error_msg = format!(
                "Got error code {}, expected {code}",
                self.response.status_code()
            );
            error!(error_msg);
            self.pretty_print_response().await;
            bail!(error_msg);
        }

        if self.success && !self.response.status_code().is_success() {
            let error_msg = format!(
                "Got error code {}, expected a success status",
                self.response.status_code()
            );
            error!(error_msg);
            self.pretty_print_response().await;
            bail!(error_msg);
        }

        if self.failure && self.response.status_code().is_success() {
            let error_msg = format!(
                "Got success code {}, expected a failure response",
                self.response.status_code()
            );
            error!(error_msg);
            self.pretty_print_response().await;
            bail!(error_msg);
        }

        Ok(self.response)
    }

    /// Helper to pretty-print a response with its payload
    pub async fn pretty_print_response(&self) {
        let payload = self.response.json::<serde_json::Value>();

        let pretty = to_string_pretty(&payload)
            .unwrap_or_else(|_| panic!("Failed to deserialize payload on failure: {:?}", payload));

        let url = self.response.request_url();
        let method = self.response.request_method();
        println!("URL: {method} {url}");
        println!("Payload:\n{pretty}");
    }
}
