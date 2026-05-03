use serde::{Serialize,Deserialize};
use sqlx::FromRow;

// pub struct User {
//     id: String,
//     email: String,
//     username: String,
// }
#[derive(Debug, Deserialize, Serialize, FromRow)]
pub struct User {
    pub id: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub synced_at: chrono::NaiveDateTime,
}
#[derive(Debug, Deserialize, Serialize, FromRow)]
pub struct Community {
    pub id: String,
    pub owner_id: String,
    pub name: String,
	pub slug: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub is_private: bool,
    pub is_paid: bool,
    pub member_count: i32,
    pub created_at: chrono::NaiveDateTime,
    pub updated_at: chrono::NaiveDateTime,
}
#[derive(Debug, Deserialize, Serialize, FromRow)]
pub struct CommunityWithSettings {
    pub id: String,
    pub owner_id: String,
    pub name: String,
	pub slug: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub is_private: bool,
    pub is_paid: bool,
    pub member_count: i32,
    pub created_at: chrono::NaiveDateTime,
    pub updated_at: chrono::NaiveDateTime,
    
    //settings
    pub allow_posts: bool,
    pub allow_comments: bool,
    pub require_approval: bool,
    pub post_approval: bool,
    
}
#[derive(Debug, Deserialize,FromRow)]
pub struct CommunitySettings {
    community_id: String,
    allow_posts: bool,
    allow_comments: bool,
    require_approval: bool,
    post_approval: bool,
}
#[derive(Debug, Deserialize, Serialize, FromRow)]
pub struct Member {
    pub user_id: String,
	pub username:Option<String>,
	pub avatar_url:Option<String>,
    pub community_id: String,
    pub role: String,
    pub state:String,
    pub joined_at: chrono::NaiveDateTime,
}

#[derive(Debug, Deserialize, Serialize, FromRow)]
pub struct MemberAccess {
    pub user_id: String,
    pub community_id: String,
    pub has_access: bool,
    pub expires_at: Option<chrono::NaiveDateTime>,
}