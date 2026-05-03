use super::handlers;
use crate::state::AppState;
use crate::middleware::auth;
use axum::middleware;
use axum::routing::{delete, patch, post,get};
use axum::{
    Router
};

use std::sync::Arc;

pub fn app_router(state: Arc<AppState>) -> Router<Arc<AppState>>{
	let public_routes = Router::new()
        .route("/internal/create", post(handlers::create_plan));

    // 2. Routes that DO need the auth middleware
    let protected_routes = Router::new()
        .route("/{plan_id}/plan", get(handlers::get_plan))
        .route("/community/{community_id}", patch(handlers::update_plan))
        .route("/community/{community_id}", delete(handlers::delete_plan))
        // Apply layer only to these specific routes
        .layer(middleware::from_fn_with_state(state.clone(), auth::jwt_middleware));

    // 3. Merge them together
    public_routes.merge(protected_routes)
    
    // Router::new()
    //     .route("/internal/create", post(handlers::create_plan))
        
    //     .route("/{plan_id}/plan", get(handlers::get_plan))
    //     .route("/community/{community_id}", patch(handlers::update_plan))
    //     .route("/community/{community_id}", delete(handlers::delete_plan))
    //     // .layer(middleware::from_fn_with_state(state.clone(), auth::jwt_middleware))
}
	