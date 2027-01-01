use std::time::Duration;

use api_client::types::Palette;
use dioxus::{
    html::{geometry::ClientPoint, input_data::MouseButton},
    prelude::*,
    web::WebEventExt,
};
use dioxus_elements::geometry::WheelDelta;
use gloo_timers::future::sleep;

use crate::{
    logic::{
        api_client::api_call,
        dom_canvas::{DOMCanvas, bytes_to_webp_image, use_dom_canvas},
    },
    state::{
        controls::ControlState,
        pixel_queue::{PixelQueue, use_pixel_queue},
        pointer_state::{PaintState, PointerState},
    },
};

/// Shows pixels painted by users
#[component]
pub fn PaintedCanvas() -> Element {
    // Used for rendering the canvas, and any calculations for panning and zooming
    let mut canvas = use_dom_canvas();
    // Used to capture pointer input for panning and zooming
    let mut canvas_input = use_signal(|| None::<web_sys::Element>);
    // Used to track how the user is currently interacting with the canvas
    let mut pointer = use_context::<PointerState>();

    let control_state = use_context::<ControlState>();

    // Connects to the updater websocket, pulls the initial image via that websocket and apply the
    // following pixel updates to the canvas.
    use_future(move || async move {
        loop {
            let socket = api_call(|c| async move { c.connect_pixel_update_socket(0).await }).await;
            let mut socket = match socket {
                Ok(socket) => socket,
                Err(error) => {
                    tracing::error!("Failed to connect update socket: {error}");
                    sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };

            // The first request is the intial webp-encoded image.
            match socket.initial_image().await {
                Ok(image_bytes) => {
                    let decoded = match bytes_to_webp_image(&image_bytes).await {
                        Ok(decoded) => decoded,
                        Err(err) => {
                            tracing::error!("Initial image sync failed, reloading canvas: {err}");
                            sleep(Duration::from_secs(1)).await;
                            continue;
                        }
                    };
                    if let Err(e) = canvas.set_canvas_image(decoded) {
                        tracing::error!("{e:?}");
                        continue;
                    };
                }
                Err(err) => {
                    tracing::error!("Initial image sync failed, reloading canvas: {err}");
                    sleep(Duration::from_secs(1)).await;
                    continue;
                }
            }

            // All follow-up messages are bulked pixel updates
            loop {
                match socket.next_update().await {
                    Ok(Some(pixels)) => {
                        if let Err(e) = canvas.update_canvas_pixels(pixels) {
                            tracing::error!("{e:?}");
                            break;
                        };
                    }
                    Ok(None) => break,
                    Err(error) => {
                        tracing::error!("Update socket failed, reloading canvas: {error}");
                        break;
                    }
                }
            }

            // The connection is gone. Do a full reload.
            sleep(Duration::from_secs(1)).await;
        }
    });

    let pixel_queue = use_pixel_queue();

    rsx! {
        div {
            class: if pointer.is_painting() { "painting" } else if pointer.is_dragging() { "dragging" },
            class: "canvas-input",
            onpointerdown: move |e| {
                onpointerdown(e, pointer, &canvas_input.read());
            },
            onpointermove: move |e| {
                onpointermove(e, canvas, pointer);
            },
            onpointerup: move |e| async move {
                onpointerup(e, pointer, canvas, pixel_queue);
            },
            onlostpointercapture: move |e| {
                pointer
                    .gesture
                    .write()
                    .release(e.as_web_event().pointer_id());
            },
            onwheel: move |e| { onwheel(e, canvas) },

            onmounted: move |el| canvas_input.set(Some(el.data().as_web_event())),

            div {
                class: "canvas-transform",
                style: canvas.style_for_transform(),
                canvas {
                    onmounted: move |el| {
                        if let Err(e) = canvas.set_element(el) {
                            tracing::error!("{e:?}");
                        }
                    },
                }
                if *control_state.show_floor_plan.read() {
                    // TODO: Parameterize the floor plan url
                    img { class: "floor-plan", src: "/floor_0.png", alt: "" }
                }
                if let PaintState::Painting { hover_position: Some(hover_position), color } = &*pointer
                    .painting
                    .read()
                {
                    div {
                        class: "pixel-preview",
                        style: pixel_preview_style(*hover_position, *color, canvas),
                    }
                }
            }

        }
    }
}

fn pixel_preview_style(hover_position: ClientPoint, color: Palette, canvas: DOMCanvas) -> String {
    let canvas_point = canvas.client_point_to_canvas_point(hover_position);
    format!(
        "left: {x}px; top: {y}px; background-color: {color}",
        x = canvas_point.x,
        y = canvas_point.y,
        color = color.as_web_hex_string()
    )
}

fn onpointermove(e: Event<PointerData>, mut canvas: DOMCanvas, mut pointer: PointerState) {
    let client_coordinates = e.client_coordinates();
    let pointer_id = e.as_web_event().pointer_id();

    // Let the canvas follow the pressed pointers
    if pointer.gesture.peek().is_tracking(pointer_id) {
        let gesture_move = pointer
            .gesture
            .write()
            .move_pointer(pointer_id, client_coordinates);
        if let Some(gesture_move) = gesture_move {
            canvas.pan_by(gesture_move.pan);
            canvas.zoom_by_factor(gesture_move.zoom, gesture_move.zoom_anchor);
        }
    }

    // If currently painting, record the current pointer position
    // so we can move the preview for the pixel that will be drawn
    let painting = *pointer.painting.read();
    if let PaintState::Painting { color, .. } = painting {
        pointer.painting.set(PaintState::Painting {
            hover_position: Some(client_coordinates),
            color,
        });
    };
}

fn onpointerdown(
    e: Event<PointerData>,
    mut pointer: PointerState,
    canvas_input: &Option<web_sys::Element>,
) {
    if e.trigger_button() != Some(MouseButton::Primary) {
        return;
    }

    // Capture the pointer.
    let pointer_id = e.as_web_event().pointer_id();
    if let Some(element) = canvas_input
        && let Err(e) = element.set_pointer_capture(pointer_id)
    {
        tracing::error!("{e:?}");
    };

    pointer
        .gesture
        .write()
        .press(pointer_id, e.client_coordinates());
}

fn onpointerup(
    e: Event<PointerData>,
    mut pointer: PointerState,
    canvas: DOMCanvas,
    pixel_queue: PixelQueue,
) {
    let pointer_id = e.as_web_event().pointer_id();
    let was_tap = pointer.gesture.write().release(pointer_id);

    // If the gesture was a tap and we're in painting mode, set a pixel
    let painting = *pointer.painting.read();
    tracing::debug!("{was_tap:?}");
    match (was_tap, painting) {
        (true, PaintState::Painting { color, .. }) => {
            let canvas_point = canvas.client_point_to_canvas_point(e.client_coordinates());
            pixel_queue.send_set_pixel(canvas_point, color);

            if let Err(e) = canvas.set_canvas_pixel(e.client_coordinates(), color) {
                tracing::error!("{e:?}");
            };

            if !pixel_queue.can_paint() {
                pointer.painting.set(PaintState::NotPainting {
                    selected_coordinates: None,
                });
            }
        }
        // Show coordinates
        (true, PaintState::NotPainting { .. }) => {
            let canvas_point = canvas.client_point_to_canvas_point(e.client_coordinates());
            pointer.painting.set(PaintState::NotPainting {
                selected_coordinates: Some(canvas_point),
            });
        }
        (true, PaintState::KioskMode) => pointer.painting.set(PaintState::NotPainting {
            selected_coordinates: None,
        }),
        _ => (),
    }
}

/// How much a single scrolled pixel, line or page zooms the canvas.
const ZOOM_PER_PIXEL: f64 = 0.002;
const ZOOM_PER_LINE: f64 = 0.07;
const ZOOM_PER_PAGE: f64 = 0.7;

/// The largest zoom step a single wheel event may cause to keeps touchpad ultra-zoom on the
/// slightest touch.
const MAX_ZOOM_STEP: f64 = 0.3;

fn onwheel(e: Event<WheelData>, mut canvas: DOMCanvas) {
    let scale_delta = match e.delta() {
        WheelDelta::Pixels(delta) => delta.y * ZOOM_PER_PIXEL,
        WheelDelta::Lines(delta) => delta.y * ZOOM_PER_LINE,
        WheelDelta::Pages(delta) => delta.y * ZOOM_PER_PAGE,
    };
    let scale_delta = scale_delta.clamp(-MAX_ZOOM_STEP, MAX_ZOOM_STEP);

    canvas.zoom_by(scale_delta, e.client_coordinates());
}
