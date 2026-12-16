use dioxus::prelude::*;

use crate::{app::Route, state::auth::AuthState};

/// Either shows that the user is logged in, or shows a link to the login page.
#[component]
pub fn AuthButton() -> Element {
    let mut auth_state = use_context::<AuthState>();

    rsx! {
        div { class: "panel",
            if auth_state.is_logged_in() {
                p { "You are logged in." }
                button { onclick: move |_| auth_state.logout(), "Logout" }
            } else {
                Link { class: "button", to: Route::Login {}, "Log in" }
            }
        }
    }
}
