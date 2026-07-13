use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use std::fmt;

#[derive(Debug)]
pub enum WalletError {
    InvalidCredentials,
    Internal,
    Forbidden,
    Unauthorized,
    NotFound,
    BadRequest(String),
}

#[derive(Serialize)]
pub struct ApiError {
    pub error: &'static str,
    pub message: String,
}
impl std::error::Error for WalletError {}

impl std::fmt::Display for WalletError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl IntoResponse for WalletError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            WalletError::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "INVALID_CREDENTIALS",
                    message: "Invalid credentials".to_string(),
                },
            ),
            WalletError::Forbidden => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "FORBIDDEN",
                    message: "Forbidden".to_string(),
                },
            ),
            WalletError::NotFound => (
                StatusCode::NOT_FOUND,
                ApiError {
                    error: "NOT_FOUND",
                    message: "Community Not found".to_string(),
                },
            ),
            WalletError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "UNAUTHORIZED",
                    message: "Unauthorized".to_string(),
                },
            ),
            WalletError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ApiError {
                    error: "INTERNAL_ERROR",
                    message: "Something went wrong".to_string(),
                },
            ),
            WalletError::BadRequest(msg) => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "BAD_REQUEST",
                    message: msg,
                },
            )
        };

        (status, Json(body)).into_response()
    }
}

