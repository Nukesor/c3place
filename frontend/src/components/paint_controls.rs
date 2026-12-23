use std::time::Duration;

use api_client::types::Palette;
use dioxus::prelude::*;
use gloo_timers::future::sleep;
use strum::IntoEnumIterator;

use crate::state::{
    pixel_queue::use_pixel_queue,
    pointer_state::{PaintState, PointerState},
};

#[component]
pub fn PaintControls() -> Element {
    let mut pointer = use_context::<PointerState>();
    let pixel_queue = use_pixel_queue();

    let mut countdown: Signal<Option<String>> = use_signal(|| None);

    use_future(move || async move {
        loop {
            sleep(Duration::from_millis(250)).await;
            countdown.set(pixel_queue.next_pixel_description())
        }
    });

    rsx! {
        div { class: "palette flex panel justify-center flex-wrap",
            if pixel_queue.can_paint() {
                if pointer.is_painting() {
                    p { class: "m-0", "Click the canvas to paint." }
                }

                p { "{pixel_queue.state.contingent} pixels left" }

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
            } else if let Some(next) = countdown() {
                p { "You can draw the next pixel in {next}." }
            }
        }
    }
}
