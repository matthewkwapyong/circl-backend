use crate::error::GatewayError;
use crate::middleware::auth::Claims;
use crate::state::AppState;
use axum::{
    extract::{Query, State, WebSocketUpgrade,Extension},
    response::IntoResponse,
};
use futures_util::{SinkExt, StreamExt};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::Deserialize;
use std::sync::Arc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

use axum::http::Request;
#[derive(Deserialize)]
pub struct WsQuery {
    pub token: String,
}

pub async fn ws_proxy_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<WsQuery>,
    Extension(claims): Extension<Claims>,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, GatewayError> {
	
    // verify ticket exists in Redis
    // for now verify as JWT token
    // let claims = decode::<Claims>(
    //     &query.token,
    //     &DecodingKey::from_secret(
    //         state.config.jwt_access_secret.as_bytes()
    //     ),
    //     &Validation::new(Algorithm::HS256),
    // )
    // .map_err(|_| GatewayError::Unauthorized)?
    // .claims;

    let inapp_ws_url = format!(
        "{}/ws?token={}",
        state
            .config
            .inapp_service_url
            .replace("http://", "ws://")
            .replace("https://", "wss://"),
        query.token
    );
    println!("inapp_ws_url: {}", inapp_ws_url);

    let mut request = inapp_ws_url.into_client_request().unwrap();
    request
        .headers_mut()
        .insert("x-user-id", format!("{}", claims.sub).parse().unwrap());

    Ok(ws.on_upgrade(move |client_socket| async move {
        if let Err(e) = bridge_websocket(client_socket, request).await {
            tracing::error!(
                error = %e,
                // user_id = %claim	s.sub,
                "WebSocket bridge error"
            );
        }
    }))
}

async fn bridge_websocket(
    client_socket: axum::extract::ws::WebSocket,
    inapp_url: Request<()>,
) -> Result<(), Box<dyn std::error::Error>> {
    // connect to inapp-service WebSocket
    let (inapp_socket, _) = connect_async(inapp_url).await?;
    println!("\n\n\n gooooooood");
    let (mut client_sink, mut client_stream) = client_socket.split();
    let (mut inapp_sink, mut inapp_stream) = inapp_socket.split();

    
    // client → inapp
    let client_to_inapp = tokio::spawn(async move {
        while let Some(msg) = client_stream.next().await {
            match msg {
                Ok(axum::extract::ws::Message::Text(text)) => {
                    inapp_sink
                        .send(tokio_tungstenite::tungstenite::Message::Text(
                            text.to_string().into(),
                        ))
                        .await
                        .ok();
                }
                Ok(axum::extract::ws::Message::Close(_)) => break,
                Err(_) => break,
                _ => {}
            }
        }
    });
  
    // inapp → client
    let inapp_to_client = tokio::spawn(async move {
        while let Some(msg) = inapp_stream.next().await {
            match msg {
                Ok(tokio_tungstenite::tungstenite::Message::Text(text)) => {
                    println!("inapp_to_client: text={}", text);
                    client_sink
                        .send(axum::extract::ws::Message::Text(text.to_string().into()))
                        .await
                        .ok();
                }
                Ok(tokio_tungstenite::tungstenite::Message::Close(_)) => break,
                Err(_) => break,
                _ => {}
            }
        }
    });

    tokio::select! {
        _ = client_to_inapp => {}
        _ = inapp_to_client => {}
    }

    Ok(())
}
