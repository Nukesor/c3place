use std::error::Error;

use api_types::{
    Palette,
    Pixel,
    PixelFollowResponse,
    PixelInfo,
    SetPixelRequest,
    SetPixelResponse,
};
use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use reqwest_websocket::{Message, Upgrade, WebSocket};

use super::{ApiClient, ApiError, ApiResult};

/// Convert a websocket error into a proper network error.
fn network_error(error: reqwest_websocket::Error) -> ApiError {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }

    ApiError::Network(message)
}

/// An open websocket connection that's used to set pixels.
pub struct PixelSocket {
    socket: WebSocket,
}

impl ApiClient {
    /// Get information about the pixel at the given position.
    pub async fn pixel_info(&self, floor: i16, x: i16, y: i16) -> ApiResult<PixelInfo> {
        self.execute_json(self.get(&format!("/api/floor/{floor}/pixel/{x}/{y}")))
            .await
    }

    /// Open the websocket connection for setting pixels.
    ///
    /// The identity of the client is used for the whole lifetime of the connection.
    pub async fn connect_pixel_socket(&self) -> ApiResult<PixelSocket> {
        let socket = self
            .get("/api/pixel/send")
            .upgrade()
            .send()
            .await
            .map_err(network_error)?
            .into_websocket()
            .await
            .map_err(network_error)?;

        Ok(PixelSocket { socket })
    }

    /// Open the websocket connection that receives the pixel updates of a specific floor.
    ///
    /// Only pixels that are set after the connection is established are received.
    pub async fn connect_pixel_update_socket(&self, floor: usize) -> ApiResult<PixelUpdateSocket> {
        let socket = self
            .get(&format!("/api/update/floor/{floor}"))
            .upgrade()
            .send()
            .await
            .map_err(network_error)?
            .into_websocket()
            .await
            .map_err(network_error)?;

        Ok(PixelUpdateSocket { socket })
    }
}

impl PixelSocket {
    /// Request a pixel to be set to the given palette color.
    pub async fn set_pixel(&mut self, floor: u8, x: u16, y: u16, color: Palette) -> ApiResult<()> {
        let request = SetPixelRequest::Pixel { floor, x, y, color };
        let message =
            Message::text_from_json(&request).map_err(|e| ApiError::Decode(e.to_string()))?;

        self.socket.send(message).await.map_err(network_error)
    }

    /// Wait for the next response of the server.
    ///
    /// Returns `None` if the connection is closed.
    pub async fn next_response(&mut self) -> ApiResult<Option<SetPixelResponse>> {
        while let Some(message) = self.socket.next().await {
            let message = message.map_err(network_error)?;

            match message {
                Message::Text(_) | Message::Binary(_) => {
                    return message
                        .json()
                        .map(Some)
                        .map_err(|e| ApiError::Decode(e.to_string()));
                }
                Message::Close { .. } => return Ok(None),
                // Ping/pong is handled automatically.
                _ => continue,
            }
        }

        Ok(None)
    }
}

/// An open websocket connection that receives the pixel updates of a single floor.
pub struct PixelUpdateSocket {
    socket: WebSocket,
}

impl PixelUpdateSocket {
    /// Get the initial image as a [`Bytes`] array.
    pub async fn initial_image(&mut self) -> ApiResult<Bytes> {
        while let Some(message) = self.socket.next().await {
            let message = message.map_err(network_error)?;

            match message {
                Message::Binary(bytes) => {
                    return Ok(bytes);
                }
                Message::Text(_) => {
                    let PixelFollowResponse::Error {
                        message,
                        source_error,
                    } = message
                        .json()
                        .map_err(|e| ApiError::Decode(e.to_string()))?;

                    return Err(ApiError::Socket {
                        message,
                        source_error,
                    });
                }
                Message::Close { .. } => {
                    return Err(ApiError::Socket {
                        message: "Socket closed during initial image transfer".into(),
                        source_error: "Socket closed unexpectedly".into(),
                    });
                }
                // Ping/pong is handled automatically.
                _ => continue,
            }
        }

        Err(ApiError::Socket {
            message: "Socket didn't send initial image transfer".into(),
            source_error: "Socket closed unexpectedly".into(),
        })
    }

    /// Wait for the next pixels that were set on the subscribed floor.
    ///
    /// The pixels arrive in the order they were set.
    /// Returns `None` if the connection is closed.
    ///
    /// In case of an [`ApiError::Socket`], you likely desynced too much.
    /// Reload the floor image and open a new socket.
    pub async fn next_update(&mut self) -> ApiResult<Option<Vec<Pixel>>> {
        while let Some(message) = self.socket.next().await {
            let message = message.map_err(network_error)?;

            match message {
                Message::Binary(bytes) => {
                    let pixels = decode_pixels(&bytes)?;
                    return Ok(Some(pixels));
                }
                Message::Text(_) => {
                    let PixelFollowResponse::Error {
                        message,
                        source_error,
                    } = message
                        .json()
                        .map_err(|e| ApiError::Decode(e.to_string()))?;

                    return Err(ApiError::Socket {
                        message,
                        source_error,
                    });
                }
                Message::Close { .. } => return Ok(None),
                // Ping/pong is handled automatically.
                _ => continue,
            }
        }

        Ok(None)
    }
}

/// Decode a compacted binary update message.
fn decode_pixels(bytes: &[u8]) -> ApiResult<Vec<Pixel>> {
    let (chunks, rest) = bytes.as_chunks::<5>();
    // This shouldn't happen
    if !rest.is_empty() {
        return Err(ApiError::Decode(format!(
            "Pixel update has an invalid length of {} bytes",
            bytes.len()
        )));
    }

    chunks
        .iter()
        .map(|chunk| Pixel::try_from_slice(chunk).map_err(ApiError::Decode))
        .collect()
}
