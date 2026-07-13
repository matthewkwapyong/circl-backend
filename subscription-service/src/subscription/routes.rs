use std::sync::Arc;
use crate::state::AppState;
use crate::subscription::handlers;
use axum::{
    Router,
    routing::{get, post},
};

pub fn subscription_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/initiate", post(handlers::initiate_subscription))
        .route("/my", get(handlers::get_my_subscriptions))
        .route("/payment/verify/{reference}", get(handlers::verify_payment_status))
        .route("/{community_id}/check", get(handlers::check_member_access))
        .route("/{id}/cancel", post(handlers::cancel_subscription))
}

pub fn internal_subscription_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/active", get(handlers::get_active_subscription_internal))
        .route("/cancel", post(handlers::cancel_subscription_internal))
}
