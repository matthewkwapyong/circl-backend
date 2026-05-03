use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use std::fmt;

#[derive(Debug)]
pub enum SubscriptionError {
    Internal,
    Forbidden,
    Unauthorized,
    NotFound,
    InvalidValue,
    InvalidToken,
    ExpiredToken,
    Conflict,
}

#[derive(Serialize)]
pub struct ApiError {
    pub error: &'static str,
    pub message: &'static str,
}

impl std::fmt::Display for SubscriptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl IntoResponse for SubscriptionError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            SubscriptionError::Forbidden => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "FORBIDDEN",
                    message: "Forbidden",
                },
            ),
            SubscriptionError::NotFound => (
                StatusCode::NOT_FOUND,
                ApiError {
                    error: "NOT_FOUND",
                    message: "Not found",
                },
            ),
            SubscriptionError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "UNAUTHORIZED",
                    message: "Unauthorized",
                },
            ),

            SubscriptionError::InvalidToken => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "INVALID_TOKEN",
                    message: "Invalid or expired token",
                },
            ),
            SubscriptionError::ExpiredToken => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "TOKEN_EXPIRED",
                    message: "Token has expired",
                },
            ),
            SubscriptionError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ApiError {
                    error: "INTERNAL_ERROR",
                    message: "Something went wrong",
                },
            ),
            SubscriptionError::InvalidValue => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "INVALID_VALUE",
                    message: "Invalid value",
                },
            ),
            SubscriptionError::Conflict => (
                StatusCode::CONFLICT,
                ApiError {
                    error: "CONFLICT",
                    message: "Conflict",
                },
            ),
            
        };

        (status, Json(body)).into_response()
    }
}
