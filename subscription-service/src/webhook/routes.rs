use axum::{
    Router,
    routing::{delete, get, patch, post, put},
};

use super::handlers;
use crate::state::AppState;

use std::sync::Arc;

pub fn app_router() -> Router<Arc<AppState>> {
    Router::new().route("/paystack", post(handlers::handle_paystack_webhook))

    // .layer(middleware::from_fn_with_state(state.clone(), auth::jwt_middleware))
}
