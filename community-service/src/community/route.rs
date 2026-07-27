use crate::state::AppState;
use axum::{
    Router,
    routing::{delete, get, patch, post, put},
};
use crate::community::handler;

use std::sync::Arc;

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/me", get(handler::get_me))
        .route("/create", post(handler::create_commmunity))
        .route("/suggested", get(handler::get_suggested_communities))
        .route("/active", get(handler::get_active_communities))
        .route("/explore", get(handler::get_explore_feed))
        .route("/search", get(handler::search_handler))
        .route("/{id}", get(handler::get_community))
       	.route("/{id}", patch(handler::update_community))
       	.route("/{id}", delete(handler::delete_community))
        // .route("/verify/{community_id}", post(handler::verify_community))
        // .route("/verify/{community_id}/owner", post(handler::verify_community))
       	.route("/{community_id}/join", post(handler::join_community))
       	.route("/{community_id}/leave", post(handler::leave_community))
       	.route("/{community_id}/members", get(handler::list_members))
       	.route("/{community_id}/members/{member_id}/accept", put(handler::accept_invite))
       	.route("/{community_id}/members/{member_id}", delete(handler::remove_member))
       	.route("/{community_id}/members/role", patch(handler::update_member_role))
        .route("/admin/metrics", get(handler::get_admin_community_metrics))
        .route("/admin/communities", get(handler::get_admin_communities))
        .route("/admin/communities/{community_id}/privacy", patch(handler::update_community_privacy))
        .route("/admin/communities/{community_id}", delete(handler::delete_community_admin))
}
