use std::sync::Arc;

use axum::Router;

use crate::state::AppState;

use super::handlers;

pub fn wallet_routes() -> Router<Arc<AppState>> {
    Router::new()
}
