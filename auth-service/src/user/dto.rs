use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    pub firstname: Option<String>,
    pub lastname: Option<String>,
    pub username: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct UserProfileResponse {
    pub id: String,
    pub firstname: Option<String>,
    pub lastname: Option<String>,
    pub email: String,
    pub username: Option<String>,
    pub has_profile_picture: bool,
    pub created_at: chrono::NaiveDateTime,
}
