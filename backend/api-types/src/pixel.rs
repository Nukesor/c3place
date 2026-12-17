use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Json-serialized payload that should be sent when setting a pixel via the websocket.
#[derive(Debug, Deserialize, Serialize)]
pub enum SetPixelRequest {
    Pixel {
        floor: u8,
        x: u16,
        y: u16,
        color: u8,
    },
}

/// Json-serialized payload that will be received upon setting a pixel via the websocket.
#[derive(Debug, Deserialize, Serialize)]
pub enum SetPixelResponse {
    Success,
    // You still have to wait a bit for the next pixel to be set.
    TooEarly(DateTime<Utc>),
    // You tried setting pixels too aggressively and have been timed out for X minutes.
    // Slow down pls.
    TooManyRequests(DateTime<Utc>),
    // Something went wrong, like a deserialization error.
    Error {
        message: String,
        source_error: String,
    },
}
