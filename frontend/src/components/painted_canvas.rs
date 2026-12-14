use dioxus::{prelude::*, web::WebEventExt};
use wasm_bindgen::JsCast;

/// Shows pixels painted by users
#[component]
pub fn PaintedCanvas() -> Element {
    let mut canvas = use_signal(|| None::<web_sys::Element>);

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
        canvas {
            width: "2000",
            height: "2000",
            onmounted: move |el| canvas.set(Some(el.data().as_web_event())),
        }
    }
}
