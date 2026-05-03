use crate::community::route::routes;
use crate::middleware::auth;
use crate::posts::route::routes as post_routes;
use crate::state::AppState;
use axum::middleware;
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
        .nest("/community/posts", post_routes())
        .nest("/community", routes())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::jwt_middleware,
        ))
        .with_state(state)
        .layer(cors_layer)
}
