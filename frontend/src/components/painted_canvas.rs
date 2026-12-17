use anyhow::anyhow;
use api_client::{ApiResult, pixel::PixelSocket, types::Palette};
use dioxus::{
    html::{geometry::ClientPoint, input_data::MouseButton},
    prelude::*,
    web::WebEventExt,
};
use wasm_bindgen::JsCast;
use web_sys::{Blob, BlobPropertyBag, ImageBitmap};

use crate::{
    logic::api_client::api_call,
    state::pointer_state::{DragState, PaintState, PointerState},
};

const MIN_SCALE: f64 = 0.1;
const MAX_SCALE: f64 = 40.0;

#[derive(Debug)]
struct CanvasTransform {
    translate: ClientPoint,
    scale: f64,
}

/// Shows pixels painted by users
#[component]
pub fn PaintedCanvas() -> Element {
    let mut canvas = use_signal(|| None::<web_sys::HtmlCanvasElement>);
    let mut canvas_input = use_signal(|| None::<web_sys::Element>);
    let mut canvas_transform = use_signal(|| CanvasTransform {
        translate: ClientPoint::zero(),
        scale: 1.0,
    });
    let mut pointer = use_context::<PointerState>();

    let pixel_socket =
        use_resource(move || api_call(|c| async move { c.connect_pixel_socket().await }));

    let image: Resource<anyhow::Result<_>> = use_resource(|| async move {
        let bytes = api_call(|client| async move { client.get_floor_image(1).await }).await?;

        let parts = js_sys::Array::new();
        let bytes = js_sys::Uint8Array::new_from_slice(&bytes);
        parts.push(bytes.as_ref());

        let options = BlobPropertyBag::new();
        options.set_type("image/webp");
        let blob = Blob::new_with_u8_array_sequence_and_options(parts.as_ref(), &options)
            .map_err(|e| anyhow!("Failed to create blob: {e:?}"))?;

        let bitmap = web_sys::window()
            .unwrap()
            .create_image_bitmap_with_blob(&blob)
            .map_err(|e| anyhow!("Failed to create image bitmap from blob: {e:?}"))?
            .await
            .map_err(|e| anyhow!("Failed to await: {e:?}"))?
            .unchecked_into::<web_sys::ImageBitmap>();

        Ok(bitmap)
    });

    use_effect(move || set_canvas_image(canvas, image));

    rsx! {
        div {
            class: if pointer.is_painting() { "painting" } else if pointer.is_dragging() { "dragging" },
            class: "canvas-input",
            onpointerdown: move |e| {
                onpointerdown(e, &canvas_transform.read(), pointer, &canvas_input.read());
            },
            onpointermove: move |e| {
                onpointermove(e, canvas_transform, pointer);
            },
            onpointerup: move |e| async move {
                onpointerup(
                    e,
                    pointer,
                    &canvas_input.read(),
                    canvas,
                    &canvas_transform.read(),
                    pixel_socket,
                )
                ;
            },
            onpointercancel: move |_| { pointer.drag.set(DragState::NotDragging) },
            onwheel: move |e| { onwheel(e, &mut canvas_transform.write()) },

            onmounted: move |el| canvas_input.set(Some(el.data().as_web_event())),

            div {
                class: "canvas-transform",
                style: format!(
                    "transform: translate({x}px, {y}px) scale({scale});",
                    x = canvas_transform.read().translate.x,
                    y = canvas_transform.read().translate.y,
                    scale = canvas_transform.read().scale,
                ),
                canvas {
                    onmounted: move |el| {
                        let converted = el
                            .data()
                            .as_web_event()
                            .dyn_into::<web_sys::HtmlCanvasElement>()
                            .unwrap();
                        canvas.set(Some(converted))
                    },
                }
                if let PaintState::Painting { hover_position: Some(hover_position), color } = &*pointer
                    .painting
                    .read()
                {
                    div {
                        class: "pixel-preview",
                        style: pixel_preview_style(*hover_position, *color, &canvas_transform.read()),
                    }
                }
            }

        }
    }
}

fn set_canvas_image(
    canvas: Signal<Option<web_sys::HtmlCanvasElement>>,
    image: Resource<anyhow::Result<ImageBitmap>>,
) {
    let Some(canvas) = canvas() else {
        return;
    };
    let image = image.read();
    let image = match &*image {
        Some(Ok(image)) => image,
        Some(Err(e)) => {
            tracing::error!("{e:?}");
            return;
        }
        None => {
            return;
        }
    };
    canvas.set_width(image.width());
    canvas.set_height(image.height());
    let context = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .unwrap();
    context
        .draw_image_with_image_bitmap(image, 0.0, 0.0)
        .unwrap();
}

fn set_canvas_pixel(
    canvas: Signal<Option<web_sys::HtmlCanvasElement>>,
    client_point: ClientPoint,
    xform: &CanvasTransform,
    color: Palette,
    mut socket: Resource<ApiResult<PixelSocket>>,
) {
    let Some(canvas) = canvas() else {
        return;
    };

    let canvas_point = client_point_to_canvas_point(client_point, xform);

    let context = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .unwrap();

    context.set_fill_style_str(&color.as_web_hex_string());
    context.fill_rect(canvas_point.x, canvas_point.y, 1.0, 1.0);

    // Send the pixel to the backend.
    // We intentionally spawn this in the background to release any locks this function holds
    // immediately.
    spawn(async move {
        if let Some(Ok(socket)) = &mut *socket.write() {
            let _ = socket
                .set_pixel(1, canvas_point.x as u16, canvas_point.y as u16, color)
                .await;
        };
    });
}

fn pixel_preview_style(
    hover_position: ClientPoint,
    color: Palette,
    xform: &CanvasTransform,
) -> String {
    let canvas_point = client_point_to_canvas_point(hover_position, xform);
    format!(
        "left: {x}px; top: {y}px; background-color: {color}",
        x = canvas_point.x,
        y = canvas_point.y,
        color = color.as_web_hex_string()
    )
}

fn client_point_to_canvas_point(
    mut client_point: ClientPoint,
    xform: &CanvasTransform,
) -> ClientPoint {
    client_point -= xform.translate.to_vector();
    client_point *= 1.0 / xform.scale;
    client_point.floor()
}

fn onpointermove(
    e: Event<PointerData>,
    mut xform: Signal<CanvasTransform>,
    mut pointer: PointerState,
) {
    let client_coordinates = e.client_coordinates();
    let drag = *pointer.drag.read();
    if let DragState::Dragging { start, .. } = drag {
        let mut xform = xform.write();
        xform.translate.x = client_coordinates.x - start.x;
        xform.translate.y = client_coordinates.y - start.y;
        pointer.drag.set(DragState::Dragging { start, moved: true });
    };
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
    canvas_transform: &CanvasTransform,
    mut pointer: PointerState,
    canvas_input: &Option<web_sys::Element>,
) {
    if e.trigger_button() != Some(MouseButton::Primary) {
        return;
    }

    let pointer_id = e.as_web_event().pointer_id();
    if let Some(element) = canvas_input {
        element.set_pointer_capture(pointer_id).unwrap();
    }

    pointer.drag.set(DragState::Dragging {
        start: (e.client_coordinates() - canvas_transform.translate).to_point(),
        moved: false,
    });
}

fn onpointerup(
    e: Event<PointerData>,
    mut pointer: PointerState,
    canvas_input: &Option<web_sys::Element>,
    canvas: Signal<Option<web_sys::HtmlCanvasElement>>,
    xform: &CanvasTransform,
    socket: Resource<ApiResult<PixelSocket>>,
) {
    let pointer_id = e.as_web_event().pointer_id();
    if let Some(element) = canvas_input {
        element.set_pointer_capture(pointer_id).unwrap();
    }
    let previous_drag_state = pointer.drag.replace(DragState::NotDragging);

    let painting = *pointer.painting.read();
    if let (DragState::Dragging { moved: false, .. }, PaintState::Painting { color, .. }) =
        (previous_drag_state, painting)
    {
        set_canvas_pixel(canvas, e.client_coordinates(), xform, color, socket);
        pointer.painting.set(PaintState::NotPainting);
    }
}

fn onwheel(e: Event<WheelData>, xform: &mut CanvasTransform) {
    let scale_delta = match e.delta() {
        dioxus_elements::geometry::WheelDelta::Pixels(delta) => delta.y,
        dioxus_elements::geometry::WheelDelta::Lines(delta) => delta.y * 0.02,
        dioxus_elements::geometry::WheelDelta::Pages(delta) => delta.y * 0.5,
    };
    let scale_factor = (-scale_delta).exp();
    let old_scale = xform.scale;
    let new_scale = (old_scale * scale_factor).clamp(MIN_SCALE, MAX_SCALE);
    let scale_factor = new_scale / old_scale;

    let coords = e.client_coordinates();
    let offset = (coords - xform.translate) * (1.0 - scale_factor);

    xform.translate += offset;

    xform.scale *= scale_factor;
}
