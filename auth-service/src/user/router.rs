use axum::{
    routing::{get, post, delete},
    Router,
};
use std::sync::Arc;
use crate::{
    state::AppState,
    middleware::auth::jwt_middleware,
};
use super::handlers::{get_profile, get_user_by_id, update_profile, upload_profile_picture, delete_profile_picture};

pub fn user_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(get_profile).put(update_profile))
        .route("/{id}", get(get_user_by_id))
        .route("/picture", post(upload_profile_picture).delete(delete_profile_picture))
        .layer(axum::middleware::from_fn(jwt_middleware))
}
