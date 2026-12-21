use api_client::types::Palette;
use dioxus::prelude::*;
use strum::IntoEnumIterator;

use crate::state::{
    pixel_queue::use_pixel_queue,
    pointer_state::{PaintState, PointerState},
};

#[component]
pub fn PaintControls() -> Element {
    let mut pointer = use_context::<PointerState>();
    let pixel_queue = use_pixel_queue();

    rsx! {
        div { class: "palette flex panel justify-center flex-wrap",
            if pointer.is_painting() {
                p { class: "m-0", "Click the canvas to paint." }
            } else if pixel_queue.can_paint() {
                if let Some(contingent) = *pixel_queue.state.contingent.read() {
                    p { "{contingent} pixels left" }
                }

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
            } else if let Some(next) = pixel_queue.next_pixel_description() {
                p { "You can draw the next pixel in {next} seconds." }
            }
        }
    }
}
