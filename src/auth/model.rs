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
    pub status:String,
    pub created_at: chrono::NaiveDateTime,
    pub email_verified: bool,
    pub updated_at: chrono::NaiveDateTime,
}

#[derive(Debug, Deserialize,FromRow)]
pub struct GoogleUserInfo {
    pub sub: String,
    pub email: String,
    pub email_verified: bool,
    pub name: Option<String>,
    pub picture: Option<String>,
}
#[derive(Debug, Deserialize,FromRow)]
pub struct OauthUserInfo {
    pub user_id: String,
    pub provider: bool,
    pub provider_user_id: String,
    pub email: String,
    pub created_at:chrono::NaiveDateTime
}
