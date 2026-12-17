use api_types::{Palette, SetPixelRequest, SetPixelResponse};
use futures_util::{SinkExt, StreamExt};
use reqwest_websocket::{Message, Upgrade, WebSocket};

use super::{ApiClient, ApiError, ApiResult};

/// An open websocket connection that's used to set pixels.
pub struct PixelSocket {
    socket: WebSocket,
}

impl ApiClient {
    /// Open the websocket connection for setting pixels.
    ///
    /// The identity of the client is used for the whole lifetime of the connection.
    pub async fn connect_pixel_socket(&self) -> ApiResult<PixelSocket> {
        let socket = self
            .get("/api/pixel/send")
            .upgrade()
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?
            .into_websocket()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;

        Ok(PixelSocket { socket })
    }
}

impl PixelSocket {
    /// Request a pixel to be set to the given palette color.
    pub async fn set_pixel(&mut self, floor: u8, x: u16, y: u16, color: Palette) -> ApiResult<()> {
        let request = SetPixelRequest::Pixel { floor, x, y, color };
        let message =
            Message::text_from_json(&request).map_err(|e| ApiError::Decode(e.to_string()))?;

        self.socket
            .send(message)
            .await
            .map_err(|e| ApiError::Network(e.to_string()))
    }

    /// Wait for the next response of the server.
    ///
    /// Returns `None` if the connection is closed.
    pub async fn next_response(&mut self) -> ApiResult<Option<SetPixelResponse>> {
        while let Some(message) = self.socket.next().await {
            let message = message.map_err(|e| ApiError::Network(e.to_string()))?;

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
