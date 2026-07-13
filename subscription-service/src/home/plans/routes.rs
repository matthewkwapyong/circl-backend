use super::handlers;
use crate::state::AppState;
// use crate::middleware::auth;
// use axum::middleware;
use axum::routing::post;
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
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE,Method::PATCH])
        .allow_origin(state.config.frontend_url.parse::<HeaderValue>().unwrap())
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);

    Router::new()
        .route("/plan", post(handlers::create_plan))
        // .layer(middleware::from_fn_with_state(state.clone(), auth::jwt_middleware))
        .with_state(state)
        .layer(cors_layer)
}
