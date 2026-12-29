use std::time::Duration;

use api_client::types::Palette;
use dioxus::prelude::*;
use gloo_timers::future::sleep;
use strum::IntoEnumIterator;

use crate::{
    logic::api_client::api_call,
    state::{
        controls::ControlState,
        pixel_queue::use_pixel_queue,
        pointer_state::{PaintState, PointerState},
    },
};

#[component]
pub fn PaintControls() -> Element {
    let mut pointer = use_context::<PointerState>();
    let pixel_queue = use_pixel_queue();

    let mut countdown: Signal<Option<String>> = use_signal(|| None);

    let mut show_floor_plan = use_context::<ControlState>();

    use_future(move || async move {
        loop {
            sleep(Duration::from_millis(250)).await;
            countdown.set(pixel_queue.next_pixel_description())
        }
    });

    // The selected coordinates along with the number id of the identity that painted them.
    let painter = use_resource(move || async move {
        let PaintState::NotPainting {
            selected_coordinates: Some(coords),
        } = *pointer.painting.read()
        else {
            return None;
        };
        let (x, y) = (coords.x as i16, coords.y as i16);
        let info = api_call(|c| async move { c.pixel_info(0, x, y).await }).await;

        Some((coords, info.ok()?.number_id?))
    });

    rsx! {
        div { class: "paint-controls flex panel items-center flex-col gap-2",
            div { class: "flex justify-between w-full gap-2 items-center",
                p { "{pixel_queue.state.contingent} / {pixel_queue.limits.read().contingent} pixels" }

                if pixel_queue.can_paint()
                    && matches!(
                        *pointer.painting.peek(),
                        PaintState::NotPainting { selected_coordinates: None }
                    )
                {
                    p { "Select a color to paint" }
                } else if let PaintState::NotPainting { selected_coordinates: Some(coords) } = *pointer
                    .painting
                    .peek()
                {
                    p {
                        "[x: {coords.x}, y: {coords.y}]"
                        // Skip the painter of a previous selection while the new one is loading.
                        if let Some(Some((painted, number_id))) = painter() && painted == coords {
                            " by #{number_id}"
                        }
                    }
                } else if let Some(next) = countdown() && !pixel_queue.can_paint() {
                    p { "You can paint the next pixel in {next}." }
                }

                if pointer.is_painting() {
                    div { class: "flex gap-2 flex-wrap content-center items-center justify-center",
                        p { "Click the canvas to paint" }

                        button {
                            onclick: move |_| {
                                pointer.stop_painting();
                            },
                            "Stop painting"
                        }

                    }
                }

                button { onclick: move |_| show_floor_plan.show_floor_plan.toggle(),
                    if *show_floor_plan.show_floor_plan.read() {
                        "Hide map"
                    } else {
                        "Show map"
                    }
                }

            }

            div { class: "palette",
                {Palette::iter().map(|color| rsx! {
                    button {
                        onclick: move |_| {
                            pointer.start_painting(&pixel_queue, color);
                        },
                        disabled: !pixel_queue.can_paint(),
                        style: "background-color: {color.as_web_hex_string()};",
                        class:
                            if pointer.is_painting_color(color) {
                            "selected"
                        },
                    }
                })}

            }
        }
    }
}
