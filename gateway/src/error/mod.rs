use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};


pub enum GatewayError {
    Unauthorized,
    Forbidden,
    ServiceUnavailable,
    BadGateway,
    RateLimitExceeded,
    Internal,
    NotFound
}

impl IntoResponse for GatewayError {
    fn into_response(self) -> Response {
        let (status, error, message) = match self {
            GatewayError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "UNAUTHORIZED",
                "Authentication required",
            ),
            GatewayError::Forbidden => (
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "You do not have permission",
            ),
            GatewayError::ServiceUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "SERVICE_UNAVAILABLE",
                "Service is temporarily unavailable",
            ),
            GatewayError::BadGateway => (
                StatusCode::BAD_GATEWAY,
                "BAD_GATEWAY",
                "Upstream service error",
            ),
            GatewayError::RateLimitExceeded => (
                StatusCode::TOO_MANY_REQUESTS,
                "RATE_LIMIT_EXCEEDED",
                "Too many requests",
            ),
            GatewayError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                "Something went wrong",
            ),
            GatewayError::NotFound => (
                StatusCode::NOT_FOUND,
                "NOT_FOUND",
                "Route not found",
            ),
        };

        (
            status,
            Json(serde_json::json!({
                "error": error,
                "message": message
            })),
        )
            .into_response()
    }
}