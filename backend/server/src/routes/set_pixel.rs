use std::{net::SocketAddr, ops::ControlFlow, time::Duration};

use api_types::{SetPixelRequest, SetPixelResponse};
use axum::{
    body::Bytes,
    extract::{
        connect_info::ConnectInfo,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
};
use axum_extra::{TypedHeader, headers};
use c3place_db::models;
use chrono::{FixedOffset, TimeZone, Utc};
use moka::ops::compute::{CompResult, Op};
use shared::{config::RateLimitConfig, log_prelude::*};
use tokio::time::Instant;
use uuid::Uuid;

use crate::{
    api::ErrorResponse,
    state::{CanvasCache, PixelSenders, RateLimitCache},
};

#[derive(Clone, Copy, Debug)]
pub struct RateLimitEntry {
    /// This single timestamp represents the last time a pixel has been set, but considering the
    /// available pixel contingent.
    ///
    /// I.e. Consider a client may have a contingent of 10 pixels with 1 pixel every 5 seconds.
    /// The client hasn't set any pixels yet and sets a single pixel.
    /// The `contingent_timer` will then be set to the value of
    /// `now() - ((10 - 1) * 5 seconds)` or `now() - 45seconds`.
    ///
    /// This allows us to keep track of the contingent in a single value over time.
    pub contingent_timer: Instant,

    /// The amount of requests a client sent since they set the last pixel.
    /// We keep track of this, as we want to discourage clients to spam requests to game the system
    /// and set pixels to the milli-second for tiny advantages.
    pub requests_since_last_pixel: usize,
}

impl Default for RateLimitEntry {
    fn default() -> Self {
        Self {
            contingent_timer: Instant::now() - Duration::from_hours(1),
            requests_since_last_pixel: Default::default(),
        }
    }
}

impl RateLimitEntry {
    /// Return the amount of pixels a user may set.
    pub fn get_contingent(&self, config: &RateLimitConfig) -> u64 {
        let elapsed_secs = self.contingent_timer.elapsed().as_secs();

        (elapsed_secs / config.seconds_per_pixel).min(config.contingent)
    }

    /// Return the time when the next pixel can be set in milliseconds
    pub fn next_pixel_in(&self, config: &RateLimitConfig) -> u64 {
        let next_pixel = self.contingent_timer
            + Duration::from_secs(config.seconds_per_pixel)
                * (self.get_contingent(config) + 1) as u32;
        next_pixel
            .saturating_duration_since(Instant::now())
            .as_millis() as u64
    }

    /// Update the timer based on the amount of set pixels.
    pub fn update_timer(&mut self, config: &RateLimitConfig, pixels: u64) {
        let contingent = self.get_contingent(config);

        if contingent == config.contingent {
            // The last set pixel has been set some time ago, so we reset the contingent_timer to a
            // relative date from now.
            self.contingent_timer = Instant::now()
                - Duration::from_secs(config.seconds_per_pixel * (config.contingent - pixels))
        } else {
            // If we got a full contingent, we're still somewhere in the last
            // `SECS_PER_PIXEL * CONTINGENT` seconds. To keep things accurate, we just move the time
            // pointer forward by the amount of set pixels.
            self.contingent_timer += Duration::from_secs(config.seconds_per_pixel * pixels)
        }
    }
    /// If a client spams messages, they get an accumulative timeout.
    pub fn timeout(&mut self, seconds: u64) {
        if self.contingent_timer.elapsed().as_millis() > 0 {
            // It's the first timeout for this client
            self.contingent_timer = Instant::now() + Duration::from_secs(seconds)
        } else {
            // They already have a timeout and we just add on top of it.
            self.contingent_timer += Duration::from_secs(seconds)
        }
    }
}

/// All context that we need during a single websocket connection.
struct WebSocketContext {
    socket: WebSocket,
    addr: SocketAddr,
    pixel_sender: PixelSenders,
    config: RateLimitConfig,
    /// The Identity that's associated with this socket.
    identity_id: Uuid,
    identity_number_id: i32,
    /// The rate limit cache that is shared between all websocket connections.
    rate_limits: RateLimitCache,
    /// The canvas cache to prevent double setting pixels
    canvas_cache: CanvasCache,
}

async fn send_error(
    ctx: &mut WebSocketContext,
    error: impl ToString,
    source_error: impl ToString,
) -> ControlFlow<(), ()> {
    // In case we got invalid json, send an error.
    let response = SetPixelResponse::Error {
        message: error.to_string(),
        source_error: source_error.to_string(),
    };
    let response_json =
        serde_json::to_string(&response).expect("Websocket responses should always be valid");

    // If the error message cannot be sent, throw an error.
    if let Err(err) = ctx
        .socket
        .send(Message::Text(response_json.clone().into()))
        .await
    {
        debug!(
            "Failed to send error message to client {}:\nerror: {err}\npayload:{response_json}",
            ctx.addr
        );

        return ControlFlow::Break(());
    }

    ControlFlow::Continue(())
}

/// Websocket for setting pixels
///
/// Requires a registered identity to be sent as authentication.
/// Either via
///
/// - A cookie with the key `identity_cookie` set to the identity uuid
/// - An `Authorization: Bearer $UUID` header
///
/// After the upgrade, the client is expected to a `SetPixelRequest` as serialized json text message
/// for every pixel it wants to set.
///
/// The server sends a `SetPixelResponse` json text message for every request.
///
/// ## How to write a well-behaving client
///
/// c3place accumulates a contingent of several pixels. So there's no need to send milli-second
/// perfect requests. Your clients should rather chill a bit and wait a few milliseconds longer than
/// necessary. If the "lost" time accumulated to another pixel, you get a contingent of `1` when
/// setting a pixel, which signals that you may immediately set another pixel without waiting.
///
/// The backend is coded in a way that your contingent is used optimally when following this
/// approach.
///
/// Spamming messages, on the other hand, will result in timeouts.
/// If you messed up bad and have a huge timeout, stop sending any requests for 30 minutes.
/// After 30 minutes of inactivity, your timeout will be automatically reset.
#[utoipa::path(
    get,
    path = "/api/pixel/send",
    tag = "pixels",
    responses(
        (status = 101, description = "Switching to the websocket protocol"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn pixel_setting_ws_handler(
    ws: WebSocketUpgrade,
    identity: models::identity::Model,
    pixel_sender: PixelSenders,
    config: RateLimitConfig,
    rate_limits: RateLimitCache,
    canvas_cache: CanvasCache,
    user_agent: Option<TypedHeader<headers::UserAgent>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> impl IntoResponse {
    let user_agent = if let Some(TypedHeader(user_agent)) = user_agent {
        user_agent.to_string()
    } else {
        String::from("Unknown browser")
    };

    debug!("Pixel setter WS: `{user_agent}` at {addr} connected.");

    // Finalize the upgrade process by returning upgrade callback.
    ws.on_upgrade(move |socket| {
        handle_pixel_setting(WebSocketContext {
            socket,
            addr,
            identity_id: identity.id,
            identity_number_id: identity.number_id,
            config,
            pixel_sender,
            rate_limits,
            canvas_cache,
        })
    })
}

/// Actual websocket statemachine handling to handle pixel setter requests.
async fn handle_pixel_setting(mut ctx: WebSocketContext) {
    let addr = ctx.addr;

    // Send a ping (unsupported by some browsers) just to kick things off and get a response
    if ctx
        .socket
        .send(Message::Ping(Bytes::from_static(&[1, 2, 3])))
        .await
        .is_ok()
    {
    } else {
        // no Error here since the only thing we can do is to close the connection.
        // If we can not send messages, there is no way to salvage the statemachine anyway.
        println!("Could not send ping to {addr}!");
        return;
    }

    // Begin the message processing loop.
    loop {
        // If we get `None` the stream has closed.
        let Some(msg) = ctx.socket.recv().await else {
            return;
        };

        // Handle the case that the client disconnected unexpectedly
        let Ok(message) = msg else {
            println!("client {addr} abruptly disconnected");
            return;
        };

        // The event ends at 6pm German time.
        // TODO: Make this globally configurable and add it to multiple places.
        let event_end = FixedOffset::east_opt(3600)
            .and_then(|cet| cet.with_ymd_and_hms(2026, 12, 30, 18, 0, 0).single())
            .expect("The event end is a valid date");
        if Utc::now() >= event_end {
            if send_response(&mut ctx, SetPixelResponse::EventEnded)
                .await
                .is_break()
            {
                return;
            }
            continue;
        }

        // Stop the loop, if the client requested a close.
        if process_message(message, &mut ctx).await.is_break() {
            return;
        }
    }
}

/// helper to print contents of messages to stdout. Has special treatment for Close.
async fn process_message(message: Message, ctx: &mut WebSocketContext) -> ControlFlow<(), ()> {
    let addr = ctx.addr;

    match message {
        Message::Text(payload) => {
            // Deserialize the message from json. If that fails, send the client an error.
            let request: SetPixelRequest = match serde_json::from_slice(payload.as_bytes()) {
                Ok(request) => request,
                Err(err) => {
                    debug!(
                        "Websocket: {addr} sent invalid payload: {:?}",
                        payload.to_string()
                    );

                    // In case we got invalid json, send an error.
                    return send_error(ctx, "Failed to deserialize json payload", err).await;
                }
            };

            return process_request(request, ctx).await;
        }
        // We don't expect binary code, so we close this connection as this is malformed traffic.
        Message::Binary(_) => {
            return ControlFlow::Break(());
        }
        Message::Close(c) => {
            if let Some(cf) = c {
                debug!(
                    "Websocket: {addr} sent close with code {} and reason `{}`",
                    cf.code, cf.reason
                );
            } else {
                debug!("Websocket: {addr} somehow sent close message without CloseFrame");
            }
            return ControlFlow::Break(());
        }
        Message::Pong(v) => {
            trace!("Websocket: {addr} sent pong with {v:?}");
        }
        Message::Ping(v) => {
            trace!("Websocket: {addr} sent ping with {v:?}");
        }
    }
    ControlFlow::Continue(())
}

/// Set the requested pixel if the identity has some contingent left and tell the client about the
/// outcome.
// TODO: Handle max requests since last pixel.
async fn process_request(
    request: SetPixelRequest,
    ctx: &mut WebSocketContext,
) -> ControlFlow<(), ()> {
    let SetPixelRequest::Pixel { floor, x, y, color } = request;
    let config = &ctx.config;
    let pixel_sender = &ctx.pixel_sender;

    // The error that's returned if something went wrong while setting the pixel.
    let mut set_pixel_error = None;
    // Whether and how long the client got timeouted
    let mut timeout = None;
    // Whether a pixel was successfully set
    let mut pixel_was_set = false;

    let result = ctx
        .rate_limits
        .entry(ctx.identity_id)
        .and_compute_with(|entry| {
            let set_pixel_error = &mut set_pixel_error;
            let too_many_requests = &mut timeout;
            let pixel_was_set = &mut pixel_was_set;

            let number_id = ctx.identity_number_id;
            let request_limit = &ctx.config.requests_per_interval;
            let request_timeout = &ctx.config.timeout_seconds;
            let canvas_cache = &ctx.canvas_cache;
            async move {
                let mut limit = entry.map(|entry| entry.into_value()).unwrap_or_default();
                if limit.get_contingent(config) == 0 {
                    // Keep track how many requests were sent on this socket to prevent message
                    // spamming between pixel set times.
                    limit.requests_since_last_pixel += 1;

                    if limit.requests_since_last_pixel > *request_limit {
                        limit.timeout(*request_timeout);
                        *too_many_requests = Some(limit.contingent_timer - Instant::now());
                    }
                    return Op::Put(limit);
                }

                let current = canvas_cache
                    .get(floor as usize)
                    .and_then(|canvas| canvas.load().get_pixel(x as usize, y as usize));
                if current == Some(color.to_color()) {
                    *pixel_was_set = true;
                    return Op::Nop;
                }

                // Only pixels that have actually been set count towards the contingent.
                if let Err(error) = pixel_sender.set_pixel(floor, x, y, color, number_id).await {
                    *set_pixel_error = Some(error);
                    return Op::Nop;
                }

                limit.update_timer(config, 1);
                limit.requests_since_last_pixel = 0;
                *pixel_was_set = true;
                Op::Put(limit)
            }
        })
        .await;

    if let Some(timeout) = timeout {
        let response = SetPixelResponse::TooManyRequests(timeout.as_millis() as u64);
        return send_response(ctx, response).await;
    }

    if let Some(error) = set_pixel_error {
        return send_error(ctx, "Failed to set pixel", error).await;
    }

    // The entry is only written if the pixel has been set.
    let limit = match result {
        CompResult::Inserted(entry) | CompResult::ReplacedWith(entry) => entry.into_value(),
        CompResult::Unchanged(entry) => entry.into_value(),
        _ => RateLimitEntry::default(),
    };

    let contingent = limit.get_contingent(config);
    let next_pixel = limit.next_pixel_in(config);

    let response = if pixel_was_set {
        SetPixelResponse::Success {
            contingent: contingent as usize,
            next_pixel,
        }
    } else {
        SetPixelResponse::TooEarly(next_pixel)
    };

    send_response(ctx, response).await?;

    ControlFlow::Continue(())
}

async fn send_response(ctx: &mut WebSocketContext, response: SetPixelResponse) -> ControlFlow<()> {
    let response_json =
        serde_json::to_string(&response).expect("Websocket responses should always be valid");

    if let Err(err) = ctx.socket.send(Message::Text(response_json.into())).await {
        debug!(
            "Failed to send pixel response to client {}:\nerror: {err}",
            ctx.addr
        );

        return ControlFlow::Break(());
    }

    ControlFlow::Continue(())
}
