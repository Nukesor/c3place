use std::{net::SocketAddr, ops::ControlFlow, time::Duration};

use api_types::{Pixel, PixelFollowResponse};
use axum::{
    body::Bytes,
    extract::{
        Path,
        connect_info::ConnectInfo,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::{IntoResponse, Response},
};
use axum_extra::{TypedHeader, headers};
use futures::FutureExt;
use shared::log_prelude::*;
use tokio::{
    sync::broadcast::{self, error::TryRecvError},
    time::{Instant, sleep},
};

use crate::{route_prelude::*, state::PixelSenders};

// Update interaval in ms;
// TODO: Make configurable
const UPDATE_INTERVAL: u64 = 500;

/// How many messages the client is allowed to send per update interval.
const MAX_MESSAGES_PER_INTERVAL: usize = 4;

/// How often a ping should be sent to the client to keep the connection alive in seconds.
const PING_INTERVAL: u64 = 20;

/// All context that we need during a single websocket connection.
struct WebSocketContext {
    socket: WebSocket,
    addr: SocketAddr,
    /// The broadcast update receiver for the subscribed floor.
    update_receiver: broadcast::Receiver<Pixel>,
}

/// Websocket for following pixel updates of a specific floor
///
/// After the upgrade, the server will push bulked pixel updates for that floor every few
/// milliseconds.
///
/// The updates are sent as binary messages where every set pixel is 5 bytes and the pixels are sent
/// in the correct temporal order.
///
/// Each 5-byte chunk is structured as follows:
///
/// - pixel[0-1]: `x` coordinate as big endian u16.
/// - pixel[2-3]: `y` coordinate as big endian u16.
/// - pixel[4]: The value of the `Palette` color as big endian u8.
///
/// If an unexpected error occurs, the server sends a json serialized `PixelFollowResponse` as text
/// before closing the socket.
///
/// In case the client significantly lags behind, a `PixelFollowResponse` is also sent.
///
/// In all error cases, the client is expected to reload the floor image and to open a new socket.
///
/// Clients are not expected to send any text or binary messages and the server will simply close
/// the socket if that happens.
#[utoipa::path(
    get,
    path = "/api/update/floor/{floor}",
    tag = "pixels",
    params(
        ("floor" = usize, Path, description = "Index of the floor to follow")
    ),
    responses(
        (status = 101, description = "Switching to the websocket protocol"),
        (status = 404, description = "Floor not found")
    )
)]
pub async fn pixel_update_ws_handler(
    ws: WebSocketUpgrade,
    user_agent: Option<TypedHeader<headers::UserAgent>>,
    Path(floor): Path<usize>,
    senders: PixelSenders,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Response {
    let user_agent = if let Some(TypedHeader(user_agent)) = user_agent {
        user_agent.to_string()
    } else {
        String::from("Unknown browser")
    };

    debug!("Pixel update WS: `{user_agent}` at {addr} connected.");

    let Some(sender) = senders.update_senders.get(floor) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    // Subscribe to the broadcast channel.
    let update_receiver = sender.subscribe();

    // Finalize the upgrade process by returning upgrade callback.
    ws.on_upgrade(move |socket| {
        handle_pixel_setting(WebSocketContext {
            socket,
            addr,
            update_receiver,
        })
    })
    .into_response()
}

/// Actual websocket statemachine handling to send pixel updates.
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

    // The point in time of the last update that was sent.
    let mut last_update = Instant::now();
    // When sending keep-alive pings, we expect a response pong.
    // TODO: Expect a pong response from the client.
    //let mut ping_sent = false;

    // Begin the message processing loop.
    //
    // Incoming messages are handled first, before any pending pixel updates are sent.
    loop {
        let now = Instant::now();

        // Handle incoming messages.
        // Incoming messages are rate-limited and we simply disconnect if too many arrive.
        let mut received_messages = 0;
        while let Some(response) = ctx.socket.recv().now_or_never() {
            // Client disconnected
            let Some(message) = response else {
                return;
            };

            // Handle the case that the client disconnected unexpectedly
            let Ok(message) = message else {
                debug!("Update websocket: client {addr} abruptly disconnected");
                return;
            };

            // Stop the loop, if the client requested a close.
            if process_message(message, &mut ctx).await.is_break() {
                return;
            }

            received_messages += 1;
            if received_messages >= MAX_MESSAGES_PER_INTERVAL {
                let _ = send_error(&mut ctx, "Shuttings socket down.", "Too many requests").await;
                return;
            }
        }

        // Send the pixel updates as a byte array.
        let mut updates = Vec::new();
        loop {
            // Handle the case that the broadcast channel overflowed and this receiver lagged
            // behind. In that case, we return an error and close the websocket.
            //
            // The client is then expected to do a full resync and re-open the socket.
            let pixel = match ctx.update_receiver.try_recv() {
                Ok(pixel) => pixel,
                Err(TryRecvError::Empty) => break,
                Err(error) => {
                    let _ = send_error(
                        &mut ctx,
                        "Lagged behind the pixel updates, a full resync is required.",
                        error,
                    )
                    .await;
                    return;
                }
            };

            updates.extend(pixel.into_u64());
        }

        if !updates.is_empty() {
            // Send the pixel updates. Kill the socket if this fails.
            if ctx
                .socket
                .send(Message::Binary(updates.into()))
                .await
                .is_err()
            {
                info!("Websocket updater: Sending an update failed. Killing socket");
                return;
            };

            last_update = Instant::now();
        } else {
            // Send a keep-alive ping to keep the connection open.
            if last_update.elapsed() >= Duration::from_secs(PING_INTERVAL) {
                if ctx.socket.send(Message::Ping(Bytes::new())).await.is_err() {
                    info!("Websocket updater: Sending keep-alive ping failed. Killing socket");
                    return;
                }
                last_update = Instant::now();
            }
        }

        // Wait a bit so that the updaters don't run in a hot loop.
        let passed_millis = now.elapsed().as_millis() as u64;
        if passed_millis < UPDATE_INTERVAL {
            sleep(Duration::from_millis(UPDATE_INTERVAL - passed_millis)).await;
        } else {
            warn!(
                "Websocket updater: Pixel update response creation took more than specified timeout"
            );
        }
    }
}

/// helper to print contents of messages to stdout. Has special treatment for Close.
async fn process_message(message: Message, ctx: &mut WebSocketContext) -> ControlFlow<(), ()> {
    let addr = ctx.addr;

    match message {
        // We don't expect any message, so we close this connection as this is malformed traffic.
        Message::Text(_) | Message::Binary(_) => {
            debug!("Updater websocket: {addr} sent an unexpected payload",);
            return send_error(
                ctx,
                "Got unexpected binary or text request on update pushing websocket",
                "Not allowed",
            )
            .await;
        }
        Message::Close(c) => {
            if let Some(cf) = c {
                debug!(
                    "Updater websocket: {addr} sent close with code {} and reason `{}`",
                    cf.code, cf.reason
                );
            } else {
                debug!("Updater websocket: {addr} somehow sent close message without CloseFrame");
            }
            return ControlFlow::Break(());
        }
        Message::Pong(v) => {
            trace!("Updater websocket: {addr} sent pong with {v:?}");
        }
        Message::Ping(v) => {
            trace!("Updater websocket: {addr} sent ping with {v:?}");
        }
    }
    ControlFlow::Continue(())
}

/// Convenience error handler
async fn send_error(
    ctx: &mut WebSocketContext,
    error: impl ToString,
    source_error: impl ToString,
) -> ControlFlow<(), ()> {
    // In case we got invalid json, send an error.
    let response = PixelFollowResponse::Error {
        message: error.to_string(),
        source_error: source_error.to_string(),
    };
    let response_json = serde_json::to_string(&response)
        .expect("Updater websocket responses should always be valid");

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

    ControlFlow::Break(())
}
