use dioxus::prelude::*;

use crate::state::pointer_state::{PaintState, PointerState};

#[component]
pub fn PaintControls() -> Element {
    let mut pointer = use_context::<PointerState>();

    rsx! {
        if pointer.is_painting() {
            div { class: "flex panel",
                p { "Click the canvas to paint." }
            }
        } else {

            button {
                onclick: move |_| {
                    pointer
                        .painting
                        .set(PaintState::Painting {
                            hover_position: None,
                        });
                },
                "Paint"
            }
        }
    }
}
