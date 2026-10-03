use crate::error::GatewayError;
use crate::state::AppState;
use axum::extract::State;
use axum::{body::Body, http::Request, middleware::Next, response::Response};
use axum_extra::extract;
use jsonwebtoken::{DecodingKey, Validation, decode};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
const PUBLIC_ROUTES: &[&'static str] = &[
    "/auth/register",
    "/auth/login",
    "/auth/refresh",
    "/auth/verify-email",
    "/auth/password-reset/request",
    "/auth/password-reset/confirm",
    "/auth/oauth/google",
    "/auth/oauth/google/callback",
    "/webhooks/paystack",
    "/health",
    "/health/services",
];
fn is_public(path: &str) -> bool {
    if PUBLIC_ROUTES.iter().any(|r| *&r.starts_with(path)) {
        return true;
    }

    // // GET /community/:slug
    // if *method == Method::GET && path.starts_with("/community/") {
    //     return true;
    // }

    // GET /subscription/plans/:id
    if path.starts_with("/subscription/plans/") {
        return true;
    }

    false
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
}
pub async fn auth_middleware(
    State(state): State<Arc<AppState>>,
    mut request: Request<Body>,
    next: Next,
) -> Result<Response, GatewayError> {
    let path = request.uri().path();

    if is_public(&path) {
        return Ok(next.run(request).await);
    }

    let token = extract_token(&request).ok_or(GatewayError::Unauthorized)?;
    // let secret = std::env::var("JWT_SECRET").expect("JWT_SECRET must be set");
    let claims = decode::<Claims>(
        &token,
        &DecodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| GatewayError::Unauthorized)?
    .claims;

    request.headers_mut().insert(
        "x-user-id",
        claims.sub.parse().map_err(|_| GatewayError::Internal)?,
    );
    request.extensions_mut().insert(claims);
    // inject x-user-id header for downstream services

    Ok(next.run(request).await)
}

pub fn extract_token(request: &Request<Body>) -> Option<String> {
    // 1. Try Authorization header: "Bearer <token>"
    if let Some(auth_header) = request.headers().get("Authorization") {
        if let Ok(value) = auth_header.to_str() {
            if let Some(token) = value.strip_prefix("Bearer ") {
                return Some(token.to_owned());
            }
        }
    }
    let cookie_jar: extract::CookieJar = extract::CookieJar::from_headers(request.headers());
    cookie_jar
        .get("access_token")
        .map(|cookie| cookie.value().to_owned())
}
