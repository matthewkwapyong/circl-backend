use crate::middleware::auth;
use crate::plans::routes::app_router as plan_routes;
use crate::webhook::routes::app_router as webhook_routes;
use crate::{
    state::AppState,
    subscription::routes::{internal_subscription_router, subscription_router},
};
use axum::middleware;
use axum::response::IntoResponse;
use axum::routing::get;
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
        .allow_origin(state.config.frontend_url.parse::<HeaderValue>().unwrap())
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);

    Router::new()
        .nest("/subscription", subscription_router())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::jwt_middleware,
        ))
        .nest("/internal/subscriptions", internal_subscription_router())
        .nest("/plan", plan_routes(state.clone()))
        .nest("/webhook", webhook_routes())
        .route("/health", get(health_handler))
        .with_state(state)
        .layer(cors_layer)
}
pub async fn health_handler() -> impl IntoResponse {
    axum::Json(serde_json::json!({
        "status": "ok",
        "service": "api-gateway",
        "version": env!("CARGO_PKG_VERSION")
    }))
}