use dioxus::prelude::*;

use crate::{
    components::{paint_controls::PaintControls, painted_canvas::PaintedCanvas},
    state::auth_state::AuthState,
};

/// Landing page
#[component]
pub fn Home() -> Element {
    let auth = use_context::<AuthState>();
    // Whether the floor plan should be drawn on top of the canvas
    let mut show_floor_plan = use_signal(|| true);

    rsx! {
        div { class: "ui-overlay flex flex-col justify-between",
            div { class: "flex justify-between gap-2 items-start",
                div { class: "panel",
                    h1 { class: "m-0", "c3place" }
                }
            }

            div { class: "flex gap-2 items-end",
                div { class: "grow",
                    if auth.is_logged_in() {
                        PaintControls {}
                    } else {
                        p { class: "panel flex justify-center m-0",
                            "Welcome to c3place! Please visit us at the Arch Linux assembly to get an account :)"
                        }
                    }
                }
                button {
                    onclick: move |_| show_floor_plan.toggle(),
                    if show_floor_plan() {
                        "Hide map"
                    } else {
                        "Show map"
                    }
                }
            }
        }

        PaintedCanvas { show_floor_plan }
    }
}
