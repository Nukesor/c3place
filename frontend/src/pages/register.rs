use dioxus::prelude::*;
use uuid::Uuid;

use crate::{app::Route, logic::api_client::api_call, state::auth_state::AuthState};

/// Allow people to register their identity
#[component]
pub fn Register(id: Uuid, signature: String) -> Element {
    let s = signature.clone();
    let response = use_resource(move || {
        let s = s.clone();
        async move { api_call(|c| async move { c.register_identity(id, &s).await }).await }
    });

    let mut auth = use_context::<AuthState>();

    use_effect(move || match &*response.read() {
        Some(Ok(_)) => {
            if let Some(url) = current_url() {
                AuthState::store_register_url(&url);
            }
            tracing::debug!("Logged in!");
            auth.login(&id.to_string());
            navigator().replace(Route::Home {});
        }
        Some(Err(e)) => tracing::error!("error registering: {e:?}"),
        _ => {}
    });

    rsx! {
        p {
            if let Some(Ok(_)) = response() {
                "Successfully registered! "

                Link { to: Route::Home {}, "Click here if you are not redirected." }
            }

            if let Some(Err(_)) = response() {
                "Error! Please report this to us!"
            }
        }
    }
}

fn current_url() -> Option<String> {
    web_sys::window()?.location().href().ok()
}
