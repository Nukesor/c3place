use std::time::Duration;

use anyhow::{Result, anyhow};
use api_client::types::{Palette, SetPixelResponse};
use dioxus::{
    hooks::{UnboundedReceiver, use_coroutine},
    html::geometry::ClientPoint,
    prelude::*,
};
use futures_util::StreamExt;
use gloo_timers::future::sleep;

use crate::logic::api_client::api_call;

#[derive(Copy, Clone)]
pub struct PixelQueue {
    queue_sender: Coroutine<Action>,
    pub state: State,
}

#[derive(Copy, Clone)]
pub struct State {
    pub next_pixel: Signal<Option<u64>>,
    pub contingent: Signal<Option<usize>>,
}

enum Action {
    SetPixel { point: ClientPoint, color: Palette },
}

pub fn use_pixel_queue_provider() {
    let next_pixel = use_signal(|| None);
    let contingent = use_signal(|| None);
    let state = State {
        next_pixel,
        contingent,
    };

    let queue_sender = use_coroutine(move |mut rx: UnboundedReceiver<Action>| async move {
        loop {
            let Ok(config) = api_call(|c| async move { c.limits().await }).await else {
                continue;
            };

            tracing::debug!("{config:?}");

            let socket = api_call(|c| async move { c.connect_pixel_socket().await }).await;

            let mut socket = match socket {
                Ok(s) => s,
                Err(e) => {
                    tracing::error!("{e:?}");
                    // wait and retry
                    sleep(Duration::from_secs(3)).await;
                    continue;
                }
            };

            while let Some(action) = rx.next().await {
                match action {
                    Action::SetPixel { point, color } => {
                        if let Err(e) = set_pixel(state, &mut socket, point, color).await {
                            // Something's broken, reset the coroutine
                            tracing::error!("{e:?}");
                            break;
                        }
                    }
                }
            }
        }
    });

    use_context_provider(|| PixelQueue {
        queue_sender,
        state,
    });
}

pub fn use_pixel_queue() -> PixelQueue {
    use_context()
}

async fn set_pixel(
    mut state: State,
    socket: &mut api_client::pixel::PixelSocket,
    point: ClientPoint,
    color: Palette,
) -> Result<()> {
    socket
        .set_pixel(0, point.x as u16, point.y as u16, color)
        .await?;

    // TODO: retry
    let Ok(Some(response)) = socket.next_response().await else {
        return Err(anyhow!("socket closed or broken"));
    };

    tracing::debug!("{response:?}");

    match response {
        SetPixelResponse::Success {
            contingent,
            next_pixel,
        } => {
            state.next_pixel.set(Some(next_pixel));
            state.contingent.set(Some(contingent));
        }
        SetPixelResponse::TooEarly(next_pixel) | SetPixelResponse::TooManyRequests(next_pixel) => {
            // TODO roll back the already drawn pixel
            state.next_pixel.set(Some(next_pixel))
        }
        SetPixelResponse::Error {
            message,
            source_error,
        } => {
            return Err(anyhow!(
                "Error setting pixel: {message}\n\nSource: {source_error}"
            ));
        }
    }

    let mut signal = *state.next_pixel.read();
    while let Some(next_pixel) = signal
        && state.contingent.read().is_some_and(|c| c == 0)
    {
        sleep(Duration::from_secs(1)).await;
        let next_val = next_pixel.saturating_sub(1000);
        if next_val > 0 {
            state.next_pixel.set(Some(next_val))
        } else {
            state.next_pixel.set(None);
            state.contingent.set(Some(1));
        }

        signal = *state.next_pixel.read();
    }

    Ok(())
}

impl PixelQueue {
    /// Set this pixel in *canvas* coordinates
    pub fn send_set_pixel(&self, point: ClientPoint, color: Palette) {
        self.queue_sender.send(Action::SetPixel { point, color });
    }

    pub fn can_paint(&self) -> bool {
        self.state.contingent.read().is_none_or(|c| c > 0)
    }

    pub fn next_pixel_description(&self) -> Option<String> {
        (*self.state.next_pixel.read()).map(|p| (p / 1000).to_string())
    }
}
