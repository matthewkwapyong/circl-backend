use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use validator::Validate;
#[derive(Deserialize, Debug, Validate)]
pub struct RegisterRequest {
    #[validate(length(min = 2, max = 50))]
    pub firstname: String,
    #[validate(length(min = 2, max = 50))]
    pub lastname: String,
    #[validate(email)]
    pub email: String,
    #[validate(custom(function = "validate_password"))]
    pub password: String,
    // #[validate(length(min = 2, max = 50))]
    // pub username: String,
}
fn validate_password(password: &str) -> Result<(), validator::ValidationError> {
    if password.len() < 8 {
        let mut err = validator::ValidationError::new("invalid_password");
        err.message = Some(Cow::from("Password must be at least 8 characters"));
        return Err(err);
    }
    if !password.chars().any(|c| c.is_uppercase()) {
        let mut err = validator::ValidationError::new("invalid_password");
        err.message = Some(Cow::from(
            "Password must contain at least one uppercase letter",
        ));
        return Err(err);
    }
    Ok(())
}

#[derive(Deserialize, Debug, Validate)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize, Debug)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Serialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
}

#[derive(Serialize, Deserialize)]
pub struct SessionResponse {
	pub refresh_token:Option<String>,
    pub access_token: String,
    pub user: Option<SessionUser>,
}

#[derive(Serialize, Deserialize)]
pub struct AuthUser {
    pub id: String,
    pub email: String,
    pub email_verified: bool,
    pub username: Option<String>,
}

#[derive(Serialize)]
pub struct Response<'a> {
    pub status: &'a str,
    pub message: &'a str,
}
#[derive(Deserialize, Serialize)]
pub struct CompleteUsernameDto {
    pub username: String,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct SessionUser {
    pub id: String,
    pub firstname: Option<String>,
    pub lastname: Option<String>,
    pub email: String,
    pub username: Option<String>,
    pub email_verified: bool,
}


#[derive(Deserialize, Serialize, Debug)]
pub struct RefreshToken {
    pub token_hash: String,
    pub revoked: bool,
    pub expires_at: chrono::NaiveDateTime,
}