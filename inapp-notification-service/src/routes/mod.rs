pub mod notifications;
use crate::middleware::auth;

use crate::state::AppState;
use crate::ws;

use axum::{
    Router,
    middleware,
    http::{
        HeaderValue,
        header::{AUTHORIZATION, CONTENT_TYPE},
        method::Method,
    },
    routing::{get, patch, post},
};
use std::sync::Arc;
use tower_http::cors::CorsLayer;

pub fn routes(state: Arc<AppState>) -> Router {
    let cors_layer = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::PATCH,
        ])
        .allow_origin("http://localhost:4000".parse::<HeaderValue>().unwrap())
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);
    Router::new()
        .route("/notifications", get(notifications::list_notifications))
        .route(
            "/notifications/unread-count",
            get(notifications::unread_count),
        )
        .route("/notifications/{id}/read", patch(notifications::mark_read))
        .route(
            "/notifications/read-all",
            post(notifications::mark_all_read),
        )
        .route("/ws-token", get(ws::ws_token_handler))
        .route("/ws", get(ws::ws_handler))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::jwt_middleware,
        ))
        .with_state(state)
        .layer(cors_layer)
}

// async fn handler2() -> impl IntoResponse {
//     println!("i was touched \n\n\n\n\n\n\n\n\n\n\n\n\n\n");
//     "hello world"
// }
// async fn handler(ws: WebSocketUpgrade) -> Response {
//     println!("i was touched \n\n\n\n\n\n\n\n\n\n\n\n\n\n");
//     ws.on_upgrade(handle_socket)
// }

// async fn handle_socket(mut socket: WebSocket) {
//     while let Some(msg) = socket.recv().await {
//         let msg = if let Ok(msg) = msg {
//             msg
//         } else {
//             // client disconnected
//             return;
//         };

//         println!("i was {msg:?} \n\n\n\n\n\n\n\n\n\n\n\n\n\n");

//         if socket.send(msg).await.is_err() {
//             // client disconnected
//             return;
//         }
//     }
// }
