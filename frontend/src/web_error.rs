use thiserror::Error;
use wasm_bindgen::JsValue;

/// An error that can be constructed from JS values.
#[derive(Error, Debug)]
pub enum WebError {
    #[error("JS error")]
    Js(JsValue),
    #[error("Failed to cast element")]
    DOMConversion(web_sys::Element),
    #[error("Anyhow error")]
    Anyhow(#[from] anyhow::Error),
}

impl From<JsValue> for WebError {
    fn from(value: JsValue) -> Self {
        Self::Js(value)
    }
}

impl From<web_sys::Element> for WebError {
    fn from(value: web_sys::Element) -> Self {
        Self::DOMConversion(value)
    }
}

impl From<js_sys::Object> for WebError {
    fn from(value: js_sys::Object) -> Self {
        Self::Js(value.into())
    }
}

pub type WebResult<T> = Result<T, WebError>;
