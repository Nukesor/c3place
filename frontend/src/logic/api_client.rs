use std::future::Future;

use api_client::{ApiClient, ApiError, ApiResult};
use dioxus::prelude::try_consume_context;

use crate::state::auth_state::AuthState;

pub fn get_authed_api_client() -> ApiClient {
    let base_url = web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_default();

    let auth_token = AuthState::get_token();

    ApiClient::new(base_url, auth_token)
}

/// Run an API call while automatically applying global error handling.
///
/// All errors are passed through, except the following:
///
/// - `401 Unauthorized` errors, which result in a cleared auth state and logout.
///
/// ```ignore
/// let group = api_call(|c| async move { c.get_current_group().await }).await?;
/// ```
pub async fn api_call<T, F, Fut>(action: F) -> ApiResult<T>
where
    F: FnOnce(ApiClient) -> Fut,
    Fut: Future<Output = ApiResult<T>>,
{
    let result = action(get_authed_api_client()).await;

    if let Err(err) = &result {
        handle_global_error(err);
    }

    result
}

/// Log users out if a unauthorized error is encountered.
pub fn handle_global_error(err: &ApiError) {
    if err.is_unauthorized()
        && let Some(mut auth) = try_consume_context::<AuthState>()
    {
        auth.logout();
    }
}
