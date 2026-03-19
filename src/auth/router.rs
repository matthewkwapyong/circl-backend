use crate::auth::controller::{self, login};
use crate::middleware::rate_limit::handle_rate_limit_error;
use crate::state::AppState;
use axum::{
    Router,
    error_handling::HandleErrorLayer,
    middleware::from_fn,
    routing::{get, post},
};

use crate::middleware::auth::jwt_middleware;
use std::sync::Arc;
use tower::ServiceBuilder;
use tower_governor::{GovernorLayer, governor::GovernorConfigBuilder};

pub fn user_router() -> Router<Arc<AppState>> {
    let config = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(60) // window
            .burst_size(5) // max requests in window
            .finish()
            .unwrap(),
    );

    Router::new()
        .route("/register", post(controller::create_user))
        .route("/verify", get(controller::verify_email))
        .route("/login", post(login))
        .route("/oauth/google", get(controller::oauth_login))
        .route("/oauth/google/callback", get(controller::oauth_callback))
        .route("/verify-refresh", post(controller::verify_refresh))
        .route("/verifySession", get(controller::verify_session))
        .route(
            "/complete-username",
            post(controller::complete_username).route_layer(from_fn(jwt_middleware)),
        )
    // .layer(
    //     ServiceBuilder::new()
    //         .layer(HandleErrorLayer::new(handle_rate_limit_error))
    //         .layer(GovernorLayer::new(config))
    //         .layer(tower::timeout::TimeoutLayer::new(
    //             std::time::Duration::from_secs(10),
    //         )),
    // )
    // .route("/register", post(create_user))
}
