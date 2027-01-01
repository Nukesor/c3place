use dioxus::prelude::*;

use crate::{
    components::{paint_controls::PaintControls, painted_canvas::PaintedCanvas},
    pages::about::About,
    state::{auth_state::AuthState, controls::ControlState, pointer_state::PointerState},
};

/// Landing page
#[component]
pub fn Home() -> Element {
    let auth = use_context::<AuthState>();

    let _ = use_context_provider(|| ControlState {
        show_floor_plan: Signal::new(true),
    });

    let pointer_state = use_context::<PointerState>();

    let mut show_about_modal = use_signal(move || *auth.newly_logged_in.peek());

    rsx! {
        if !pointer_state.is_kiosk_mode() {
            div { class: "ui-overlay flex flex-col justify-between items-center gap-2",
                div { class: "flex justify-between gap-2 items-start w-full",
                    div { class: "panel",
                        h1 { class: "m-0", "c3place.de" }
                    }

                    button { onclick: move |_| show_about_modal.toggle(), "About" }
                }

                if show_about_modal() {
                    About { onclose: move || show_about_modal.set(false) }
                }

                if auth.is_logged_in() {
                    PaintControls {}
                } else {
                    p { class: "panel flex justify-center m-0",
                        "Welcome to c3place! Please visit us at the Arch Linux assembly to get an account :)"
                    }
                }
            }
        }

        PaintedCanvas {}
    }
}
