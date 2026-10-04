use crate::middleware::{audit, auth, rate_limit, request_id};
use crate::routes::{health_handler, health_services_handler, proxy_handler};
use crate::state::AppState;
use crate::ws::ws_proxy_handler;
use axum::http::{
    HeaderValue, Method,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use axum::{
    Router, middleware as axum_middleware,
    routing::{any, get},
};
use reqwest::header::COOKIE;
use std::sync::Arc;
use tower::ServiceBuilder;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

pub fn build_app(state: Arc<AppState>) -> Router {
    dbg!("\n\n\n{:?}",&state.config.frontend_url);
    let cors = CorsLayer::new()
        .allow_origin(
            state
                .config
                .frontend_url
                .parse::<HeaderValue>()
                .expect("Invalid FRONTEND_URL"),
        )
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE,COOKIE, "x-request-id".parse().unwrap()])
        .allow_credentials(true);

    Router::new()
        // health endpoints (no rate limit, no auth)
        .route("/health", get(health_handler))
        .route("/health/services", get(health_services_handler))
        // WebSocket proxy
        .route("/ws", get(ws_proxy_handler))
        // catch-all proxy
        .route("/{*path}", any(proxy_handler))
        .layer(
            ServiceBuilder::new()
                .layer(TraceLayer::new_for_http())
                .layer(cors)
                .layer(axum_middleware::from_fn_with_state(
                    Arc::clone(&state),
                    request_id::request_id_middleware,
                ))
                .layer(axum_middleware::from_fn_with_state(
                    Arc::clone(&state),
                    auth::auth_middleware,
                ))
                .layer(axum_middleware::from_fn_with_state(
                    Arc::clone(&state),
                    audit::audit_middleware,
                ))
        )
        .with_state(state)
}
