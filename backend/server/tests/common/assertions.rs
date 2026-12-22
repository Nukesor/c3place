use std::fmt::Debug;

use api_client::ApiResult;

/// Expect a request to fail with a specific HTTP status code.
#[track_caller]
pub fn expect_code<T: Debug>(result: ApiResult<T>, code: u16) {
    let status = result.as_ref().err().and_then(|error| error.status());

    if status.map(|status| status.as_u16()) != Some(code) {
        panic!("Expected a failure with status code {code}, got {result:?}");
    }
}

/// Expect a request to be rejected by the server with any HTTP error status.
#[track_caller]
pub fn expect_failure<T: Debug>(result: ApiResult<T>) {
    let status = result.as_ref().err().and_then(|error| error.status());
    if status.is_none() {
        panic!("Expected a failure status code, got {result:?}");
    }
}
