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
        pixel_queue::{PixelQueue, use_pixel_queue},
        pointer_state::{DragState, PaintState, PointerState},
        show_floor_plan::{self, ShowFloorPlan},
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

    let mut show_floor_plan = use_context::<ShowFloorPlan>();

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
                    canvas.set_canvas_image(decoded)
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
                    Ok(Some(pixels)) => canvas.update_canvas_pixels(pixels),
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
                onpointerdown(e, canvas, pointer, &canvas_input.read());
            },
            onpointermove: move |e| {
                onpointermove(e, canvas, pointer);
            },
            onpointerup: move |e| async move {
                onpointerup(e, pointer, &canvas_input.read(), canvas, pixel_queue);
            },
            onpointercancel: move |_| { pointer.drag.set(DragState::NotDragging) },
            onwheel: move |e| { onwheel(e, canvas) },

            onmounted: move |el| canvas_input.set(Some(el.data().as_web_event())),

            div {
                class: "canvas-transform",
                style: canvas.style_for_transform(),
                canvas { onmounted: move |el| { canvas.set_element(el) } }
                if show_floor_plan.0() {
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

    // Move the canvas to the new pointer position
    let drag = *pointer.drag.read();
    if let DragState::Dragging { start, .. } = drag {
        canvas.set_translate((client_coordinates - start).to_point());
        pointer.drag.set(DragState::Dragging { start, moved: true });
    };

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
    canvas: DOMCanvas,
    mut pointer: PointerState,
    canvas_input: &Option<web_sys::Element>,
) {
    if e.trigger_button() != Some(MouseButton::Primary) {
        return;
    }

    // Capture the pointer
    let pointer_id = e.as_web_event().pointer_id();
    if let Some(element) = canvas_input {
        element.set_pointer_capture(pointer_id).unwrap();
    }

    // Start dragging
    pointer.drag.set(DragState::Dragging {
        start: (e.client_coordinates() - canvas.transform.read().translate).to_point(),
        moved: false,
    });
}

fn onpointerup(
    e: Event<PointerData>,
    mut pointer: PointerState,
    canvas_input: &Option<web_sys::Element>,
    canvas: DOMCanvas,
    pixel_queue: PixelQueue,
) {
    // Free the captured pointer
    let pointer_id = e.as_web_event().pointer_id();
    if let Some(element) = canvas_input {
        element.set_pointer_capture(pointer_id).unwrap();
    }

    // Stop dragging
    let previous_drag_state = pointer.drag.replace(DragState::NotDragging);

    // If the mouse didn't move at all while dragging, and we're in painting
    // mode, set a pixel
    let painting = *pointer.painting.read();
    if let (DragState::Dragging { moved: false, .. }, PaintState::Painting { color, .. }) =
        (previous_drag_state, painting)
    {
        let canvas_point = canvas.client_point_to_canvas_point(e.client_coordinates());
        pixel_queue.send_set_pixel(canvas_point, color);

        canvas.set_canvas_pixel(e.client_coordinates(), color);
        if !pixel_queue.can_paint() {
            pointer.painting.set(PaintState::NotPainting);
        }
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
