use crate::{state::AppState, subscription::routes::subscription_router};
use crate::plans::routes::app_router as plan_routes;
use crate::middleware::auth;
use axum::middleware;
use crate::webhook::routes::app_router as webhook_routes;
// use axum::routing::post;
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
        .allow_origin("http://localhost:4000".parse::<HeaderValue>().unwrap())
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);

    Router::new()
        .nest("/subscription", subscription_router())
        .layer(middleware::from_fn_with_state(state.clone(), auth::jwt_middleware))
        .nest("/plan", plan_routes(state.clone()))
        .nest("/webhook", webhook_routes())
        .with_state(state)
        .layer(cors_layer)
}
