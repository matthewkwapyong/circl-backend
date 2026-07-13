pub mod connection;

use crate::error::InappError;
use crate::jwt::Claims;
use crate::state::AppState;
use axum::{
    extract::{
        Extension, Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::{IntoResponse, Json},
};
use futures_util::{SinkExt, StreamExt};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing_subscriber::fmt::format;
use uuid::Uuid;

#[derive(Deserialize, Debug)]
pub struct WsQuery {
    pub token: String,
}

#[derive(Serialize)]
pub struct WsTokenResponse {
    pub ws_token: String,
}

pub async fn ws_token_handler(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<WsTokenResponse>, InappError> {
    let ws_token = cuid::cuid2();
    let mut redis = state.redis.clone();
    let _: () = redis
        .set_ex(ws_token.clone(), claims.sub, 30)
        .await
        .unwrap();

    // state
    //     .connections
    //     .ws_tokens
    //     .insert(ws_token.clone(), claims.sub.clone());

    // // Optional: remove the token after 30 seconds if not used
    // let state_clone = state.clone();
    // let token_clone = ws_token.clone();
    // tokio::spawn(async move {
    //     tokio::time::sleep(tokio::time::Duration::from_secs(30)).await;
    //     state_clone.connections.ws_tokens.remove(&token_clone);
    // });

    Ok(Json(WsTokenResponse { ws_token }))
}

pub async fn ws_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<WsQuery>,
    headers: axum::http::HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, InappError> {
    println!("inapp_ws_handler: token={}", query.token);
    let user_id = headers
        .get("x-user-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let mut redis = state.redis.clone();
    let user = redis
        .get::<String, String>(query.token)
        .await
        .map_err(|err| {
            tracing::error!(e =%err, "reddis err");
            InappError::Internal
        })?;

    // // Retrieve user_id from the short-lived token
    // let (_, user_id) = state
    //     .connections
    //     .ws_tokens
    //     .remove(&query.token)
    //     .ok_or(InappError::Unauthorized)?;

    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state, user)))
}

async fn handle_socket(socket: WebSocket, state: Arc<AppState>, user_id: String) {
    let (mut sink, mut stream) = socket.split();

    // create channel for sending messages to this client
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();

    // register connection
    state.connections.insert(&user_id, tx);

    tracing::info!(user_id = %user_id, "WebSocket connected");

   
    // write task — sends messages from channel to WebSocket client
    let write_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if sink.send(Message::from(msg)).await.is_err() {
                break;
            }
        }
    });

    // read task — listens for messages from client (ping/pong/close)
    let user_id_clone = user_id.clone();
    let read_task = tokio::spawn(async move {
        while let Some(msg) = stream.next().await {
            match msg {
                Ok(Message::Close(_)) => break,
                Ok(Message::Ping(data)) => {
                    // axum handles pong automatically
                    tracing::debug!(user_id = %user_id_clone, "Ping received");
                }
                Err(e) => {
                    tracing::error!(
                        error = %e,
                        user_id = %user_id_clone,
                        "WebSocket error"
                    );
                    break;
                }
                _ => {}
            }
        }
    });

    // wait for either task to finish
    tokio::select! {
        _ = write_task => {}
        _ = read_task => {}
    }

    // cleanup on disconnect
    state.connections.remove(&user_id);
    tracing::info!(user_id = %user_id, "WebSocket disconnected");
}
