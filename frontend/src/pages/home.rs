use dioxus::prelude::*;

use crate::{
    components::{paint_controls::PaintControls, painted_canvas::PaintedCanvas},
    state::auth_state::AuthState,
};

/// Landing page
#[component]
pub fn Home() -> Element {
    let auth = use_context::<AuthState>();

    rsx! {
        div { class: "ui-overlay flex flex-col justify-between",
            div { class: "flex justify-between gap-2 items-start",
                div { class: "panel",
                    h1 { class: "m-0", "c3place" }
                    p { "A collaborative canvas for the Chaos Communication Congress" }
                }
            }

            if auth.is_logged_in() {
                PaintControls {}
            } else {
                p { class: "panel flex justify-center",
                    "Welcome to c3place! Please visit us at the Arch Linux assembly to get an account :)"
                }
            }
        }

        PaintedCanvas {}
    }
}
