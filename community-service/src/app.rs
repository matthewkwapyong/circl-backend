use crate::community::handler;
use crate::community::route::routes;
use crate::middleware::auth;
use crate::posts::route::routes as post_routes;
use crate::state::AppState;
use axum::middleware;

use axum::response::IntoResponse;
use axum::{
    Router,
    http::{
        HeaderValue,
        header::{AUTHORIZATION, CONTENT_TYPE},
        method::Method,
    },
    routing::get,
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
        .nest("/community/posts", post_routes())
        .nest("/community", routes())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::jwt_middleware,
        ))
        .route(
            "/community/verify/{community_id}",
            get(handler::verify_community),
        )
        .route(
            "/community/verify/{community_id}/owner",
            get(handler::verify_community),
        )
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
