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


    // pub email_verified: bool,
    // pub username: Option<String>,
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

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct SessionUser {
    pub id: String,
    pub firstname: Option<String>,
    pub lastname: Option<String>,
    pub email: String,
    pub username: Option<String>,
    pub email_verified: bool,
    pub status: String,
    pub roles: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct AdminAuthMetricsDto {
    pub total_users: i64,
    pub active_users: i64,
    pub suspended_users: i64,
}

#[derive(Serialize, Deserialize)]
pub struct AdminUserDto {
    pub id: String,
    pub email: String,
    pub username: Option<String>,
    pub firstname: Option<String>,
    pub lastname: Option<String>,
    pub status: String,
    pub created_at: chrono::NaiveDateTime,
    pub roles: Vec<String>,
}

#[derive(Deserialize)]
pub struct UpdateUserStatusDto {
    pub status: String,
}

#[derive(Deserialize)]
pub struct PasswordResetRequestDto {
    pub email: String,
}

#[derive(Deserialize)]
pub struct PasswordResetConfirmDto {
    pub token: String,
    pub new_password: String,
}


#[derive(Serialize, sqlx::FromRow)]
pub struct InternalUserDto {
    pub id: String,
    pub username: Option<String>,
    pub email: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct InternalUserFullDto {
    pub id: String,
    pub firstname: Option<String>,
    pub lastname: Option<String>,
    pub username: Option<String>,
    pub email: String,
}

#[derive(Serialize, Deserialize,)]
pub struct InternalUserDtoBatchRequest {
	pub users: Vec<String>,
}