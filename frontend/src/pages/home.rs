use dioxus::prelude::*;

use crate::{app::Route, components::painted_canvas::PaintedCanvas, state::auth::AuthState};

/// Landing page
#[component]
pub fn Home() -> Element {
    let mut auth_state = use_context::<AuthState>();

    rsx! {

        div { class: "ui-overlay",

            h1 { "c3place" }
            p { "A collaborative canvas for the Chaos Communication Congress" }
            if auth_state.is_logged_in() {
                p { "You are logged in." }
                button { onclick: move |_| auth_state.logout(), "Logout" }
            } else {
                Link { to: Route::Login {}, "Log in" }
            }
        }

        PaintedCanvas {}
    }
}
