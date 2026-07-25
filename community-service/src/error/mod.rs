use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use std::fmt;

#[derive(Debug)]
pub enum CommunityError {
    InvalidCredentials,
    Internal,
    Forbidden,
    Unauthorized,
    NotFound,
    SubscriptionRequired,
    
    CommunityAlreadyExists,
    
    UserIsMember,
    UserIsNotOwner,
    UserIsNotMember,
    
    PostNotAllowed,
    PostNotFound,
    NotPostOwner,
    
    CommentNotFound,
    NotCommentOwner,
    
    
    InvalidInput(String),
    RoleDoesNotExist,
    LackPermissions,
    UserSuspended,
}

#[derive(Serialize)]
pub struct ApiError {
    pub error: &'static str,
    pub message: String,
}
impl std::error::Error for CommunityError {}

impl std::fmt::Display for CommunityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl IntoResponse for CommunityError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            CommunityError::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "INVALID_CREDENTIALS",
                    message: "Invalid credentials".to_string(),
                },
            ),
            CommunityError::Forbidden => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "FORBIDDEN",
                    message: "Forbidden".to_string(),
                },
            ),
            CommunityError::NotFound => (
                StatusCode::NOT_FOUND,
                ApiError {
                    error: "NOT_FOUND",
                    message: "Community Not found".to_string(),
                },
            ),
            CommunityError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                ApiError {
                    error: "UNAUTHORIZED",
                    message: "Unauthorized".to_string(),
                },
            ),
            CommunityError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ApiError {
                    error: "INTERNAL_ERROR",
                    message: "Something went wrong".to_string(),
                },
            ),
            CommunityError::UserIsMember => (
                StatusCode::CONFLICT,
                ApiError {
                    error: "CONFLICT",
                    message: "User is already a member".to_string(),
                },
            ),
            CommunityError::SubscriptionRequired => (
                StatusCode::CONFLICT,
                ApiError {
                    error: "SUBSCRIPTION_REQUIRED",
                    message: "Subscription is required".to_string(),
                },
            ),
            CommunityError::PostNotAllowed => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "POST_NOT_ALLOWED",
                    message: "Posts are not allowed in this community".to_string(),
                },
            ),
            
            CommunityError::UserIsNotOwner => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "USER_NOT_OWNER",
                    message: "User is not the owner of the community".to_string(),
                },
            ),
            CommunityError::UserIsNotMember => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "USER_NOT_MEMBER",
                    message: "User is not a member of the community".to_string(),
                },
            ),
            CommunityError::RoleDoesNotExist => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "ROLE_DOES_NOT_EXISTS",
                    message: "The role selected is invalid".to_string(),
                },
            ),
            CommunityError::InvalidInput(msg) => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "INVALID_INPUT",
                    message: msg,
                },
            ),
            CommunityError::LackPermissions => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "LACK_PERMISSIONS",
                    message: "You dont have the permissions for this action".to_string(),
                },
            ),
            CommunityError::PostNotFound => (
                StatusCode::NOT_FOUND,
                ApiError {
                    error: "POST_NOT_FOUND",
                    message: "Post not found".to_string(),
                },
            ),
            CommunityError::NotPostOwner => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "NOT_POST_OWNER",
                    message: "User is not the owner of the post".to_string(),
                },
            ),
            CommunityError::CommentNotFound => (
                StatusCode::NOT_FOUND,
                ApiError {
                    error: "COMMENT_NOT_FOUND",
                    message: "Comment not found".to_string(),
                },
            ),
            CommunityError::NotCommentOwner => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "NOT_COMMENT_OWNER",
                    message: "User is not the owner of the comment".to_string(),
                },
            ),
            CommunityError::CommunityAlreadyExists => (
                StatusCode::BAD_REQUEST,
                ApiError {
                    error: "COMMUNITY_ALREADY_EXISTS",
                    message: "Community already exists".to_string(),
                },
            ),
            CommunityError::UserSuspended => (
                StatusCode::FORBIDDEN,
                ApiError {
                    error: "USER_SUSPENDED",
                    message: "Your account is suspended. Write actions are disabled.".to_string(),
                },
            ),
            
        };

        (status, Json(body)).into_response()
    }
}
