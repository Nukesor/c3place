use dioxus::{
    html::{geometry::ClientPoint, input_data::MouseButton},
    prelude::*,
    web::WebEventExt,
};
use wasm_bindgen::JsCast;

#[derive(Debug, Clone)]
struct Position {
    x: f64,
    y: f64,
}

impl From<ClientPoint> for Position {
    fn from(point: ClientPoint) -> Self {
        Position {
            x: point.x,
            y: point.y,
        }
    }
}

#[derive(Debug)]
struct CanvasTransform {
    translate: Position,
}

enum Interaction {
    Dragging { start: Position },
    None,
}

/// Shows pixels painted by users
#[component]
pub fn PaintedCanvas() -> Element {
    let mut canvas = use_signal(|| None::<web_sys::Element>);
    let mut canvas_input = use_signal(|| None::<web_sys::Element>);
    let mut canvas_transform = use_signal(|| CanvasTransform {
        translate: Position { x: 0.0, y: 0.0 },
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

        context.begin_path();

        context
            .arc(75.0, 75.0, 50.0, 0.0, std::f64::consts::PI * 2.0)
            .unwrap();

        context.move_to(110.0, 75.0);
        context
            .arc(75.0, 75.0, 35.0, 0.0, std::f64::consts::PI)
            .unwrap();

        context.move_to(65.0, 65.0);
        context
            .arc(60.0, 65.0, 5.0, 0.0, std::f64::consts::PI * 2.0)
            .unwrap();

        context.move_to(95.0, 65.0);
        context
            .arc(90.0, 65.0, 5.0, 0.0, std::f64::consts::PI * 2.0)
            .unwrap();

        context.stroke();
    });

    rsx! {
        div {
            class: "canvas-input",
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
                        start: Position {
                            x: e.client_coordinates().x - canvas_transform.read().translate.x,
                            y: e.client_coordinates().y - canvas_transform.read().translate.y,
                        },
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
            onpointercancel: move |_| {},
            onwheel: move |_| {},

            onmounted: move |el| canvas_input.set(Some(el.data().as_web_event())),

            canvas {
                width: "2000",
                height: "2000",
                style: format!(
                    "transform: translate({x}px, {y}px);",
                    x = canvas_transform.read().translate.x,
                    y = canvas_transform.read().translate.y,
                ),
                onmounted: move |el| canvas.set(Some(el.data().as_web_event())),
            }
        }
    }
}
