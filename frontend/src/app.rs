use dioxus::prelude::*;

use crate::{
    logic::api_client::get_authed_api_client,
    pages::{home::Home, login::Login},
    state::auth::AuthState,
};

/// All routes in the application.
#[derive(Clone, Routable, Debug, PartialEq)]
pub enum Route {
    #[route("/")]
    Home {},
    #[route("/login")]
    Login {},
}

/// Root application component.
///
/// Provides the global [`AuthState`] context, initialised with default values.
#[component]
pub fn App() -> Element {
    // Remove the wasm loading spinner once Dioxus has mounted.
    use_effect(move || {
        if let Some(document) = web_sys::window().and_then(|w| w.document())
            && let Ok(Some(loader)) = document.query_selector(".wasm-loader")
        {
            loader.remove();
        }
    });

    let mut auth = use_context_provider(|| AuthState {
        logged_in: Signal::new(AuthState::get_token().is_some()),
        user_id: Signal::new(None),
    });

    // Validate the stored session token on startup to detect expired sessions.
    // If the token is rejected by the server (401), clear local auth state.
    use_effect(move || {
        if auth.is_logged_in() {
            spawn(async move {
                let client = get_authed_api_client();
                match client.get_current_user().await {
                    Ok(user) => {
                        auth.user_id.set(Some(user.id));
                    }
                    Err(err) if err.is_unauthorized() => {
                        auth.logout();
                    }
                    Err(_) => {}
                }
            });
        }
    });

    rsx! {
        document::Stylesheet { href: asset!("/assets/base.css") }
        document::Stylesheet { href: asset!("/assets/utilities.css") }
        document::Stylesheet { href: asset!("/assets/components.css") }
        Router::<Route> {}
    }
}
