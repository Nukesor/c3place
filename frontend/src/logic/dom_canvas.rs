use anyhow::anyhow;
use api_client::{
    ApiResult,
    pixel::PixelSocket,
    types::{Palette, Pixel},
};
use bytes::Bytes;
use dioxus::{html::geometry::ClientPoint, prelude::*, web::WebEventExt};
use wasm_bindgen::JsCast;
use web_sys::{Blob, BlobPropertyBag, HtmlCanvasElement, ImageBitmap};

const MIN_SCALE: f64 = 0.1;
const MAX_SCALE: f64 = 40.0;

#[derive(Clone, Copy)]
pub struct DOMCanvas {
    element: Signal<Option<HtmlCanvasElement>>,
    pub transform: Signal<Transform>,
}

#[derive(Debug)]
pub struct Transform {
    pub translate: ClientPoint,
    pub scale: f64,
}

impl Transform {
    fn identity() -> Self {
        Transform {
            translate: ClientPoint::zero(),
            scale: 1.0,
        }
    }
}

pub fn use_dom_canvas() -> DOMCanvas {
    DOMCanvas {
        element: use_signal(|| None),
        transform: use_signal(Transform::identity),
    }
}

/// Convert raw bytes to something we can draw using the DOM canvas API.
pub async fn bytes_to_webp_image(bytes: &Bytes) -> anyhow::Result<ImageBitmap> {
    let parts = js_sys::Array::new();
    let bytes = js_sys::Uint8Array::new_from_slice(bytes);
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
}

impl DOMCanvas {
    pub fn set_element(&mut self, el: Event<MountedData>) {
        let converted = el
            .data()
            .as_web_event()
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .unwrap();
        self.element.set(Some(converted));
    }

    pub fn set_canvas_image(&self, image: Resource<anyhow::Result<ImageBitmap>>) {
        let Some(canvas) = &*self.element.read() else {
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

    /// Bulk-update some of pixels on the canvas.
    pub fn update_canvas_pixels(&self, pixels: Vec<Pixel>) {
        let Some(canvas) = &*self.element.read() else {
            return;
        };

        let context = canvas
            .get_context("2d")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::CanvasRenderingContext2d>()
            .unwrap();

        for pixel in pixels {
            context.set_fill_style_str(&pixel.color.as_web_hex_string());
            context.fill_rect(pixel.x.into(), pixel.y.into(), 1.0, 1.0);
        }
    }

    pub fn set_canvas_pixel(
        &self,
        client_point: ClientPoint,
        color: Palette,
        mut socket: Resource<ApiResult<PixelSocket>>,
    ) {
        let Some(canvas) = &*self.element.read() else {
            return;
        };

        let canvas_point = self.client_point_to_canvas_point(client_point);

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
                    .set_pixel(0, canvas_point.x as u16, canvas_point.y as u16, color)
                    .await;
            };
        });
    }

    pub fn set_translate(&mut self, translate: ClientPoint) {
        self.transform.write().translate = translate;
    }

    pub fn zoom_by(&mut self, delta: f64, mouse_position: ClientPoint) {
        let mut xform = self.transform.write();
        let scale_factor = (-delta).exp();
        let old_scale = xform.scale;
        let new_scale = (old_scale * scale_factor).clamp(MIN_SCALE, MAX_SCALE);
        let scale_factor = new_scale / old_scale;

        let offset = (mouse_position - xform.translate) * (1.0 - scale_factor);

        xform.translate += offset;

        xform.scale *= scale_factor;
    }

    pub fn client_point_to_canvas_point(&self, mut client_point: ClientPoint) -> ClientPoint {
        client_point -= self.transform.read().translate.to_vector();
        client_point *= 1.0 / self.transform.read().scale;
        client_point.floor()
    }

    pub fn style_for_transform(&self) -> String {
        format!(
            "transform: translate({x}px, {y}px) scale({scale});",
            x = self.transform.read().translate.x,
            y = self.transform.read().translate.y,
            scale = self.transform.read().scale,
        )
    }
}
