use crate::state::AppState;
use crate::wallet::routes::wallet_routes;
use axum::middleware;
use crate::middleware::auth;
use axum::{
    Router,
    http::{
        HeaderValue,
        header::{AUTHORIZATION, CONTENT_TYPE},
        method::Method,
    },
};
use std::sync::Arc;
use tower_http::cors::CorsLayer;

pub fn app_router(state: Arc<AppState>) -> Router {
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
        .nest("/wallet", wallet_routes())
        .nest("/withdrawal", wallet_routes())
        // .nest("/community", routes())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::jwt_middleware,
        ))
        .with_state(state)
        .layer(cors_layer)
}
