use std::env;

use crate::auth::error::AuthError;
use crate::auth::jwt;
use crate::auth::jwt::map_jwt_error;
use crate::middleware;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use sqlx::PgPool;

pub struct RequireRole(pub String);

impl<S> FromRequestParts<S> for RequireRole
where
    S: Send + Sync,
{
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // 1. extract token
        let token = middleware::auth::extract_token_from_headers(&parts.headers)
            .ok_or(AuthError::JwtMissing)?;

        // 2. decode jwt → get user_id
        let claims = jwt::decode_access_jwt(&token, &env::var("JWT_SECRET").unwrap())
            .map_err(map_jwt_error)?;

        // 3. fetch role from DB
        let pool = parts
            .extensions
            .get::<PgPool>()
            .ok_or(AuthError::Internal)?;

        let role = sqlx::query_scalar!(
            "SELECT r.name FROM roles r
             JOIN user_roles ur ON ur.role_id = r.id
             WHERE ur.user_id = $1
             LIMIT 1",
            claims.sub
        )
        .fetch_optional(pool)
        .await
        .map_err(|_| AuthError::Internal)?
        .unwrap_or_else(|| "user".to_string());

        Ok(RequireRole(role))
    }
}
