use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use std::fmt;

#[derive(Debug)]
pub enum AuthError {
    EmailTaken,
    UsernameTaken,
    InvalidCredentials,
    Internal,
    EmailNotVerified,
    EmailAlreadyVerified,
    Forbidden,
    Unauthorized,
    NotFound,
    UserSuspended,

    InvalidToken,
    ExpiredToken,
    TokenReuseDetected,
    OAuthStateInvalid,
    OAuthCodeExchangeFailed,
    OAuthUserInfoFailed,
    OAuthProviderError,

    JwtInvalid,
    JwtExpired,
    JwtMissing,
    JwtMalformed,
    JwtSignatureInvalid,
}

#[derive(Serialize)]
pub struct ApiError {
    pub error: &'static str,
    pub message: &'static str,
}
impl std::error::Error for AuthError {}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            AuthError::EmailTaken => (
                StatusCode::CONFLICT,
                ApiError {
                    error: "EMAIL_TAKEN",
                    message: "Email already in use",
                },
            ),
            AuthError::UsernameTaken => (
                StatusCode::CONFLICT,
                ApiError {
                    error: "USERNAME_TAKEN",
                    message: "Username already in use",
                },
            ),
            AuthError::EmailAlreadyVerified => (
                StatusCode::CONFLICT,
                ApiError {
                    error: "EMAIL_ALREADY_VERIFIED",
                    message: "Email is already verified",
                },
            ),
            AuthError::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "INVALID_CREDENTIALS",
                    message: "Invalid credentials",
                },
            ),
            AuthError::EmailNotVerified => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "EMAIL_NOT_VERIFIED",
                    message: "Please verify your email before logging in",
                },
            ),
            AuthError::Forbidden => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "FORBIDDEN",
                    message: "Forbidden",
                },
            ),
            AuthError::NotFound => (
                StatusCode::NOT_FOUND,
                ApiError {
                    error: "NOT_FOUND",
                    message: "Not found",
                },
            ),
            AuthError::UserSuspended => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "USER_SUSPENDED",
                    message: "Your account has been suspended. Please contact platform support.",
                },
            ),
            AuthError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "UNAUTHORIZED",
                    message: "Unauthorized",
                },
            ),
            
            AuthError::InvalidToken => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "INVALID_TOKEN",
                    message: "Invalid or expired token",
                },
            ),
            AuthError::ExpiredToken => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "TOKEN_EXPIRED",
                    message: "Token has expired",
                },
            ),
            AuthError::TokenReuseDetected => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "TOKEN_REUSE_DETECTED",
                    message: "Session invalidated due to suspicious activity",
                },
            ),

            AuthError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ApiError {
                    error: "INTERNAL_ERROR",
                    message: "Something went wrong",
                },
            ),

            AuthError::OAuthStateInvalid => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "OAUTH_STATE_INVALID",
                    message: "Invalid OAuth state",
                },
            ),
            AuthError::OAuthCodeExchangeFailed => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "OAUTH_CODE_EXCHANGE_FAILED",
                    message: "Failed to exchange OAuth code",
                },
            ),
            AuthError::OAuthUserInfoFailed => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "OAUTH_USERINFO_FAILED",
                    message: "Failed to fetch OAuth user info",
                },
            ),
            AuthError::OAuthProviderError => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "OAUTH_PROVIDER_ERROR",
                    message: "OAuth provider error",
                },
            ),

            AuthError::JwtMissing => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "JWT_MISSING",
                    message: "Authentication token missing",
                },
            ),
            AuthError::JwtInvalid => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "JWT_INVALID",
                    message: "Invalid authentication token",
                },
            ),
            AuthError::JwtExpired => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "JWT_EXPIRED",
                    message: "Authentication token expired",
                },
            ),
            AuthError::JwtMalformed => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "JWT_MALFORMED",
                    message: "Malformed authentication token",
                },
            ),
            AuthError::JwtSignatureInvalid => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "JWT_SIGNATURE_INVALID",
                    message: "Invalid token signature",
                },
            ),
        };

        (status, Json(body)).into_response()
    }
}
