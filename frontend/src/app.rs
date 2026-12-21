use dioxus::prelude::*;
use uuid::Uuid;

use crate::{
    logic::api_client::get_authed_api_client,
    pages::{home::Home, login::Login, register::Register},
    state::{
        auth_state::AuthState,
        pixel_queue::use_pixel_queue_provider,
        pointer_state::PointerState,
    },
};

/// All routes in the application.
#[derive(Clone, Debug, PartialEq, Routable)]
pub enum Route {
    #[route("/")]
    Home {},
    #[route("/login")]
    Login {},
    #[route("/register?:id&:signature")]
    Register { id: Uuid, signature: String },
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
        group_id: Signal::new(None),
        just_registered: Signal::new(false),
    });

    use_context_provider(PointerState::new);

    use_pixel_queue_provider();

    // Validate the stored session token on startup to detect expired sessions.
    // If the token is rejected by the server (401), clear local auth state.
    use_effect(move || {
        if auth.is_logged_in() {
            spawn(async move {
                let client = get_authed_api_client();
                match client.get_current_group().await {
                    Ok(group) => {
                        auth.group_id.set(Some(group.id));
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
