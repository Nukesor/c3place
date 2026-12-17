use api_client::types::Palette;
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

            div { class: "palette panel flex gap-2 justify-center",
                {Palette::iter().map(|color| rsx! {
                    button {
                        onclick: move |_| {
                            pointer
                                .painting
                                .set(PaintState::Painting {
                                    hover_position: None,
                                    color
                                });
                        },
                        style: "background-color: {color.as_web_hex_string()};",
                    }
                })}
            }
        }
    }
}
