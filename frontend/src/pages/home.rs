use dioxus::prelude::*;

use crate::components::{auth_button::AuthButton, painted_canvas::PaintedCanvas};

/// Landing page
#[component]
pub fn Home() -> Element {
    rsx! {

        div { class: "ui-overlay",

            div { class: "flex justify-between gap-2",
                div { class: "panel",
                    h1 { "c3place" }
                    p { "A collaborative canvas for the Chaos Communication Congress" }
                }
                AuthButton {}
            }
        }

        PaintedCanvas {}
    }
}
