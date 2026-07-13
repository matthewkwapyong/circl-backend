use serde::Deserialize;
use sqlx::FromRow;

#[derive(Debug, Deserialize,FromRow)]
pub struct User {
    pub id: String,
    pub firstname: Option<String>,
    pub lastname: Option<String>,
    pub email: String,
    pub password_hash: String,
    pub username: Option<String>,
    pub has_profile_picture: bool,
    pub status:String,
    pub created_at: chrono::NaiveDateTime,
    pub email_verified: bool,
    pub updated_at: chrono::NaiveDateTime,
}

#[derive(Debug, Deserialize,FromRow)]
pub struct GoogleUserInfo {
    pub sub: String,
    pub name: Option<String>,
    pub email: String,
    pub email_verified: bool,
    
}
// #[derive(Debug, Deserialize,FromRow)]

