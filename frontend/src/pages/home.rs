use dioxus::prelude::*;

use crate::{
    components::{paint_controls::PaintControls, painted_canvas::PaintedCanvas},
    state::{auth_state::AuthState, show_floor_plan::ShowFloorPlan},
};

/// Landing page
#[component]
pub fn Home() -> Element {
    let auth = use_context::<AuthState>();

    use_context_provider(|| ShowFloorPlan(Signal::new(true)));

    rsx! {
        div { class: "ui-overlay flex flex-col justify-between",
            div { class: "flex justify-between gap-2 items-start",
                div { class: "panel",
                    h1 { class: "m-0", "c3place" }
                }
            }

            if auth.is_logged_in() {
                PaintControls {}
            } else {
                p { class: "panel flex justify-center m-0",
                    "Welcome to c3place! Please visit us at the Arch Linux assembly to get an account :)"
                }
            }
        }

        PaintedCanvas {}
    }
}
