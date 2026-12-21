use api_client::types::Palette;
use dioxus::prelude::*;
use strum::IntoEnumIterator;

use crate::state::pointer_state::{PaintState, PointerState};

#[component]
pub fn PaintControls() -> Element {
    let mut pointer = use_context::<PointerState>();

    rsx! {
        div { class: "palette flex panel gap-2 justify-center flex-wrap",
            if pointer.is_painting() {
                p { class: "m-0", "Click the canvas to paint." }
            } else {
                {Palette::iter().map(|color| rsx! {
                    button {
                        onclick: move |_| {
                            pointer
                                .painting
                                .set(PaintState::Painting {
                                    hover_position: None,
                                    color,
                                });
                        },
                        style: "background-color: {color.as_web_hex_string()};",
                    }
                })}
            }
        }
    }
}
