use dioxus::{
    html::{geometry::ClientPoint, input_data::MouseButton},
    prelude::*,
    web::WebEventExt,
};
use wasm_bindgen::JsCast;
use web_sys::CanvasRenderingContext2d;

const MIN_SCALE: f64 = 0.1;
const MAX_SCALE: f64 = 40.0;

#[derive(Debug)]
struct CanvasTransform {
    translate: ClientPoint,
    scale: f64,
}

enum Interaction {
    Dragging { start: ClientPoint },
    None,
}

/// Shows pixels painted by users
#[component]
pub fn PaintedCanvas() -> Element {
    let mut canvas = use_signal(|| None::<web_sys::Element>);
    let mut canvas_input = use_signal(|| None::<web_sys::Element>);
    let mut canvas_transform = use_signal(|| CanvasTransform {
        translate: ClientPoint::zero(),
        scale: 1.0,
    });
    let mut interaction = use_signal(|| Interaction::None);

    use_effect(move || {
        let Some(canvas) = canvas() else {
            return;
        };

        let canvas = canvas.dyn_into::<web_sys::HtmlCanvasElement>().unwrap();

        let context = canvas
            .get_context("2d")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::CanvasRenderingContext2d>()
            .unwrap();

        for x in 0..40 {
            for y in 0..20 {
                draw_smiley(
                    &context,
                    ClientPoint::new((x * 50).into(), (y * 100).into()),
                );
            }
        }
    });

    rsx! {
        div {
            class: if matches!(*interaction.read(), Interaction::Dragging { .. }) {
                "canvas-input dragging"
            } else {
                "canvas-input"
            },
            onpointerdown: move |e| {
                if e.trigger_button() != Some(MouseButton::Primary) {
                    return;
                }

                let pointer_id = e.as_web_event().pointer_id();
                if let Some(element) = canvas_input() {
                    element.set_pointer_capture(pointer_id).unwrap();
                }

                interaction
                    .set(Interaction::Dragging {
                        start: (e.client_coordinates() - canvas_transform.read().translate)
                            .to_point(),
                    });
            },
            onpointermove: move |e| {
                let client_coordinates = e.client_coordinates();
                let Interaction::Dragging { start } = &*interaction.read() else {
                    return;
                };

                let mut xform = canvas_transform.write();
                xform.translate.x = client_coordinates.x - start.x;
                xform.translate.y = client_coordinates.y - start.y;
            },
            onpointerup: move |e| {
                interaction.set(Interaction::None);

                let pointer_id = e.as_web_event().pointer_id();
                if let Some(element) = canvas_input() {
                    element.set_pointer_capture(pointer_id).unwrap();
                }
            },
            onpointercancel: move |_| { interaction.set(Interaction::None) },
            onwheel: move |e| { onwheel(e, &mut canvas_transform.write()) },

            onmounted: move |el| canvas_input.set(Some(el.data().as_web_event())),

            canvas {
                width: "2000",
                height: "2000",
                style: format!(
                    "transform: translate({x}px, {y}px) scale({scale});",
                    x = canvas_transform.read().translate.x,
                    y = canvas_transform.read().translate.y,
                    scale = canvas_transform.read().scale,
                ),
                onmounted: move |el| canvas.set(Some(el.data().as_web_event())),
            }
        }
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

    xform.translate = xform.translate + offset;

    xform.scale *= scale_factor;
}

fn draw_smiley(context: &CanvasRenderingContext2d, offset: ClientPoint) {
    context.begin_path();

    context
        .arc(
            offset.x + 75.0,
            offset.y + 75.0,
            50.0,
            0.0,
            std::f64::consts::PI * 2.0,
        )
        .unwrap();

    context.move_to(offset.x + 110.0, offset.y + 75.0);
    context
        .arc(
            offset.x + 75.0,
            offset.y + 75.0,
            35.0,
            0.0,
            std::f64::consts::PI,
        )
        .unwrap();

    context.move_to(offset.x + 65.0, offset.y + 65.0);
    context
        .arc(
            offset.x + 60.0,
            offset.y + 65.0,
            5.0,
            0.0,
            std::f64::consts::PI * 2.0,
        )
        .unwrap();

    context.move_to(offset.x + 95.0, offset.y + 65.0);
    context
        .arc(
            offset.x + 90.0,
            offset.y + 65.0,
            5.0,
            0.0,
            std::f64::consts::PI * 2.0,
        )
        .unwrap();

    context.stroke();
}
