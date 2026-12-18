use std::{net::SocketAddr, ops::ControlFlow};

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
use shared::log_prelude::*;

use crate::state::PixelSenders;

/// All context that we need during a single websocket connection.
struct WebSocketContext {
    socket: WebSocket,
    addr: SocketAddr,
    // TODO: Per identity rate limiting.
    _identity: models::identity::Model,
    pixel_sender: PixelSenders,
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

/// The handler for the websocket initialization HTTP request.
///
/// After this completes, the actual switching from HTTP to websocket protocol will occur.
pub async fn pixel_setting_ws_handler(
    ws: WebSocketUpgrade,
    identity: models::identity::Model,
    pixel_sender: PixelSenders,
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
            _identity: identity,
            pixel_sender,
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

/// helper to print contents of messages to stdout. Has special treatment for Close.
async fn process_request(
    request: SetPixelRequest,
    ctx: &mut WebSocketContext,
) -> ControlFlow<(), ()> {
    let SetPixelRequest::Pixel { floor, x, y, color } = request;

    if let Err(error) = ctx.pixel_sender.set_pixel(floor, x, y, color).await {
        send_error(ctx, "Failed to set pixel", error).await?
    }

    ControlFlow::Continue(())
}
