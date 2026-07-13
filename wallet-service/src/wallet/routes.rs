use std::sync::Arc;

use axum::Router;

use crate::state::AppState;

use super::handlers;

pub fn wallet_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", axum::routing::get(handlers::get_wallet))
        .route(
            "/transactions",
            axum::routing::get(handlers::get_transactions),
        )
        .route(
            "/withdrawals",
            axum::routing::get(handlers::get_withdrawals),
        )
        .route(
            "/verify-account",
            axum::routing::get(handlers::verify_account),
        )
        .route("/withdraw", axum::routing::post(handlers::withdraw))
        .route("/banks", axum::routing::get(handlers::get_banks))
}
