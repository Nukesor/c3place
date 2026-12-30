use std::time::Duration;

use anyhow::Result;
use api_client::types::{Limits, Palette, SetPixelResponse};
use dioxus::{
    hooks::{UnboundedReceiver, use_coroutine},
    html::geometry::ClientPoint,
    prelude::*,
};
use futures_util::StreamExt;
use gloo_timers::future::sleep;
use web_time::Instant;

use crate::{
    logic::api_client::api_call,
    state::pointer_state::{PaintState, PointerState},
};

#[derive(Copy, Clone)]
pub struct PixelQueue {
    queue_sender: Coroutine<Action>,
    pub state: State,
    pub limits: Signal<Limits>,
}

#[derive(Copy, Clone)]
pub struct State {
    pub next_pixel: Signal<Option<Instant>>,
    pub contingent: Signal<usize>,
}

enum Action {
    SetPixel { point: ClientPoint, color: Palette },
}

pub fn use_pixel_queue_provider() {
    let next_pixel = use_signal(|| None);
    let contingent = use_signal(|| 0);
    let mut state = State {
        next_pixel,
        contingent,
    };

    let mut limits = Signal::new(Limits {
        seconds_per_pixel: 20,
        contingent: 20,
        current_contingent: None,
        next_pixel: None,
    });

    let pointer_state = use_context::<PointerState>();

    let queue_sender = use_coroutine(move |mut rx: UnboundedReceiver<Action>| async move {
        loop {
            if let Err(e) = try_run(&mut state, &mut limits, pointer_state, &mut rx).await {
                tracing::error!("{e:?}");
                // wait and retry
                sleep(Duration::from_secs(3)).await;
            };
        }
    });

    use_context_provider(|| PixelQueue {
        queue_sender,
        state,
        limits,
    });
}

async fn try_run(
    state: &mut State,
    limits: &mut Signal<Limits>,
    pointer_state: PointerState,
    rx: &mut UnboundedReceiver<Action>,
) -> Result<()> {
    // Set contingent by querying server
    let config = api_call(|c| async move { c.limits().await }).await?;

    tracing::debug!("{config:?}");
    state
        .contingent
        .set(config.current_contingent.unwrap_or(config.contingent) as usize);

    state.next_pixel.set(
        config
            .next_pixel
            .map(|next_pixel| Instant::now() + Duration::from_millis(next_pixel)),
    );
    set_next_pixel(*state);
    limits.set(config);

    // Connect to socket for writing
    let mut socket = api_call(|c| async move { c.connect_pixel_socket().await }).await?;

    // Process incoming messages indefinitely
    while let Some(action) = rx.next().await {
        match action {
            Action::SetPixel { point, color } => {
                set_pixel(*state, &mut socket, point, color, pointer_state).await?;
            }
        }
    }

    Ok(())
}

pub fn use_pixel_queue() -> PixelQueue {
    use_context()
}

async fn set_pixel(
    mut state: State,
    socket: &mut api_client::pixel::PixelSocket,
    point: ClientPoint,
    color: Palette,
    mut pointer_state: PointerState,
) -> Result<()> {
    socket
        .set_pixel(0, point.x as u16, point.y as u16, color)
        .await?;

    // TODO: retry
    let response = socket
        .next_response()
        .await?
        .context("Socket closed or broken")?;

    tracing::debug!("{response:?}");

    match response {
        SetPixelResponse::Success {
            contingent,
            next_pixel,
        } => {
            state
                .next_pixel
                .set(Some(Instant::now() + Duration::from_millis(next_pixel)));
            state.contingent.set(contingent);
        }
        SetPixelResponse::TooEarly(next_pixel) | SetPixelResponse::TooManyRequests(next_pixel) => {
            state.contingent.set(0);
            // TODO roll back the already drawn pixel
            state
                .next_pixel
                .set(Some(Instant::now() + Duration::from_millis(next_pixel)));
        }
        SetPixelResponse::Error {
            message,
            source_error,
        } => {
            anyhow::bail!("Error setting pixel: {message}\n\nSource: {source_error}");
        }
        SetPixelResponse::EventEnded => {
            // TODO: Stop any retry logic and show a message to the user.
            anyhow::bail!("Event has ended :)");
        }
    }

    if *state.contingent.peek() == 0 && pointer_state.is_painting() {
        pointer_state.painting.set(PaintState::NotPainting {
            selected_coordinates: None,
        });
    }

    set_next_pixel(state);

    Ok(())
}

/// Add one pixel to the contingent, once the next_pixel countdown finished.
fn set_next_pixel(mut state: State) {
    let Some(next) = *state.next_pixel.peek() else {
        return;
    };

    if *state.contingent.peek() != 0 {
        return;
    }

    // Wait in the background
    spawn(async move {
        sleep(next.saturating_duration_since(Instant::now())).await;

        // Skip if a newer countdown replaced this one in the meantime.
        if *state.next_pixel.peek() == Some(next) {
            *state.contingent.write() += 1;
        }
    });
}

impl PixelQueue {
    /// Set this pixel in *canvas* coordinates
    pub fn send_set_pixel(&self, point: ClientPoint, color: Palette) {
        self.queue_sender.send(Action::SetPixel { point, color });
    }

    pub fn can_paint(&self) -> bool {
        *self.state.contingent.read() > 0
    }

    pub fn next_pixel_description(&self) -> Option<String> {
        (*self.state.next_pixel.read())
            .map(|p| format_duration(p.saturating_duration_since(Instant::now())))
    }
}

fn format_duration(duration: Duration) -> String {
    let total_seconds = duration.as_secs();
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;

    let plural = |value: u64, unit: &str| {
        if value == 1 {
            format!("{value} {unit}")
        } else {
            format!("{value} {unit}s")
        }
    };

    match (minutes, seconds) {
        (0, seconds) => plural(seconds, "second"),
        (minutes, 0) => plural(minutes, "minute"),
        (minutes, seconds) => format!(
            "{} {}",
            plural(minutes, "minute"),
            plural(seconds, "second")
        ),
    }
}
