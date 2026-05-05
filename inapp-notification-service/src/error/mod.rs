use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use std::fmt;

#[derive(Debug)]
pub enum InappError {
    InvalidCredentials,
    Internal,
    Forbidden,
    Unauthorized,
    NotFound,
    
    LackPermissions
}

#[derive(Serialize)]
pub struct ApiError {
    pub error: &'static str,
    pub message: String,
}
impl std::error::Error for InappError {}

impl std::fmt::Display for InappError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl IntoResponse for InappError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            InappError::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "INVALID_CREDENTIALS",
                    message: "Invalid credentials".to_string(),
                },
            ),
            InappError::Forbidden => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "FORBIDDEN",
                    message: "Forbidden".to_string(),
                },
            ),
            InappError::NotFound => (
                StatusCode::NOT_FOUND,
                ApiError {
                    error: "NOT_FOUND",
                    message: "Community Not found".to_string(),
                },
            ),
            InappError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "UNAUTHORIZED",
                    message: "Unauthorized".to_string(),
                },
            ),
            InappError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ApiError {
                    error: "INTERNAL_ERROR",
                    message: "Something went wrong".to_string(),
                },
            ),
            InappError::LackPermissions => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "LACK_PERMISSIONS",
                    message: "You dont have the permissions for this action".to_string(),
                },
            )
        };
        (status, Json(body)).into_response()
    }
}
