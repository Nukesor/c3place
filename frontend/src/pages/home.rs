use dioxus::prelude::*;

use crate::components::{
    auth_button::AuthButton,
    paint_controls::PaintControls,
    painted_canvas::PaintedCanvas,
};

/// Landing page
#[component]
pub fn Home() -> Element {
    rsx! {
        div { class: "ui-overlay flex flex-col justify-between",
            div { class: "flex justify-between gap-2 items-start",
                div { class: "panel",
                    h1 { "c3place" }
                    p { "A collaborative canvas for the Chaos Communication Congress" }
                }
                AuthButton {}
            }

            PaintControls {}
        }

        PaintedCanvas {}
    }
}
