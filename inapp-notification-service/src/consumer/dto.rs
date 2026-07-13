pub struct NotificationInsertBase {
    pub actor_id: String,
    pub target_id: String,
    pub notification_type: String,
    pub entity_type: String,
    pub message: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct Notification {
    pub id: String,
    pub recipient_id: String,
    pub actor_id: String,
    pub r#type: String,
    pub is_read: bool,
    pub created_at: chrono::NaiveDateTime,
    pub meta_data: serde_json::Value,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct PostLikedMetadata {
    pub actor_username: String,
    pub post_id: String,
    pub post_title: String,
    pub community_slug: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct PostCommentedMetadata {
    pub actor_username: String,
    pub post_id: String,
    pub post_title: String,
    pub comment_id: String,
    pub comment_preview: String,
    pub community_slug: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct CommentRepliedMetadata {
    pub actor_username: String,
    pub comment_id: String,
    pub comment_preview: String,
    pub parent_comment_id: String,
    pub post_id: String,
    pub community_slug: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct CommentLikedMetadata {
    pub actor_username: String,
    pub comment_id: String,
    pub comment_preview: String,
    pub post_id: String,
    pub community_slug: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct MemberJoinedMetadata {
    pub actor_username: String,
    pub community_id: String,
    pub community_name: String,
}
