use crate::controller::{self, login};
use crate::state::AppState;
use axum::response::IntoResponse;
use axum::{
    Router,
    middleware::from_fn,
    routing::{get, post, patch},
};

use crate::middleware::auth::jwt_middleware;
use std::sync::Arc;

pub fn auth_router() -> Router<Arc<AppState>> {
    // let config = Arc::new(
    //     GovernorConfigBuilder::default()
    //         .per_second(1) // window
    //         .burst_size(5) // max requests in window
    //         .finish()
    //         .unwrap(),
    // );
    // let governor_limiter = config.limiter().clone();
    // let interval = std::time::Duration::from_secs(1);
    // // a separate background task to clean up
    // std::thread::spawn(move || {
    //     loop {
    //         std::thread::sleep(interval);
    //         tracing::info!("rate limiting storage size: {}", governor_limiter.len());
    //         governor_limiter.retain_recent();
    //     }
    // });

    Router::new()
        .route("/register", post(controller::create_user))
        .route("/login", post(login))
        .route("/oauth/google", get(controller::oauth_login))
        .route("/oauth/google/callback", get(controller::oauth_callback))
        .route("/verify-refresh", post(controller::verify_refresh))
        .route("/verifySession", get(controller::verify_session))
        .route("/verify-email", get(controller::verify_email))
        .route(
            "/resend-verification",
            post(controller::resend_verification_email),
        )
        .route(
            "/password-reset-request",
            post(controller::password_reset_request),
        )
        .route("/password-reset", post(controller::password_reset))
        .route("/logout", post(controller::logout))
        .route(
            "/complete-username",
            post(controller::complete_username).route_layer(from_fn(jwt_middleware)),
        )
        .route("/verify_access", get(controller::verify_access_token))
        .route(
            "/internal/users/batch",
            post(controller::get_batch_user_internal),
        )
        .route(
            "/internal/users/{user_id}",
            get(controller::get_user_internal),
        )
        .route(
            "/internal/users/{user_id}/full",
            get(controller::get_user_internal_full),
        )
        .route(
            "/admin/metrics",
            get(controller::get_admin_metrics).route_layer(from_fn(jwt_middleware)),
        )
        .route(
            "/admin/users",
            get(controller::get_admin_users).route_layer(from_fn(jwt_middleware)),
        )
        .route(
            "/admin/users/{user_id}/status",
            patch(controller::update_user_status).route_layer(from_fn(jwt_middleware)),
        )

    // .layer(
    //     ServiceBuilder::new()
    //         .layer(HandleErrorLayer::new(|e: axum::BoxError| async move {
    //             (reqwest::StatusCode::TOO_MANY_REQUESTS, "too many requests")
    //         }))
    //         .layer(GovernorLayer::new(config))
    //         .layer(tower::timeout::TimeoutLayer::new(
    //             std::time::Duration::from_secs(10),
    //         )),
    // )
    // .layer(GovernorLayer::new(config))
    // .layer(
    //     ServiceBuilder::new()
    //         // .layer(HandleErrorLayer::new(handle_rate_limit_error))
    //         .layer(GovernorLayer::new(config))
    // )
    // .route("/register", post(create_user))
}
