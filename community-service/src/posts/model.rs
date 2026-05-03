use crate::dto::user::User;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct Post {
    pub id: String,
    pub community_id: String,
    pub slug: Option<String>,
    pub author_id: String,
    pub post_type: String,
    pub title: Option<String>,
    pub body: Option<String>,
    pub link_url: Option<String>,
    pub likes: i32,
    pub is_liked: Option<bool>,
    pub comment_count: i32,
    pub is_pinned: bool,
    pub is_locked: bool,
    pub created_at: chrono::NaiveDateTime,
    pub updated_at: chrono::NaiveDateTime,
    pub media: Option<Json<Vec<PostMedia>>>,
    pub author: Option<Json<User>>,
}
#[derive(Serialize, Deserialize,Clone)]
pub struct PostMedia {
    pub id: String,
    pub post_id: String,
    pub media_type: String,
    pub url: String,
    pub position: i32,
}


#[derive(Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    pub post_id: String,
    pub author_id: String,
    pub author:Option<Json<User>>,
    pub parent_id: Option<String>,
    pub body: String,
    pub likes: i32,
    pub is_liked: Option<bool>,
    pub is_deleted: bool,
    pub created_at: chrono::NaiveDateTime,
    pub updated_at: chrono::NaiveDateTime,
}
