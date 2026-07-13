use crate::state::AppState;

use super::handler;
use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{delete, get, patch, post},
};

use std::sync::Arc;

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/feed",
            get(handler::get_feed_posts),
        )
        .route(
            "/{community_slug}/{post_id}/comments/{comment_id}/vote/{action}",
            post(handler::like_comment),
        )
        .route(
            "/{community_slug}/{post_id}/comments/{parent_id}/replies",
            get(handler::get_comment_replies),
        )
        .route(
            "/{community_slug}/{post_id}/comments",
            post(handler::create_comment),
        )
        .route(
            "/{community_slug}/{post_id}/comments",
            get(handler::get_comments),
        )
        .route(
            "/{community_slug}/{post_id}/comments/{comment_id}",
            patch(handler::update_comment),
        )
        .route(
            "/{community_slug}/{post_id}/comments/{comment_id}",
            delete(handler::delete_comment),
        )
        .route(
            "/{community_slug}/{post_id}/vote/{action}",
            post(handler::like_post),
        )
        .route("/{community_slug}/{post_id}", patch(handler::update_post))
        .route("/{community_slug}/{post_id}", delete(handler::delete_post))
        .route("/{community_slug}/{post_id}", get(handler::get_single_post))
        .route("/{community_id}", get(handler::get_posts))
        .route("/{community_id}", post(handler::create_post))
        .layer(DefaultBodyLimit::disable())
        .layer(DefaultBodyLimit::max(51200))
}
