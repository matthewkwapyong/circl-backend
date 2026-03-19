use crate::auth::error::AuthError;
use crate::auth::jwt::{Claims, map_jwt_error};
use axum::http::HeaderMap;
use axum::{extract::Request, middleware::Next, response::Response};
use axum_extra::extract;
use jsonwebtoken::{DecodingKey, Validation, decode};

pub async fn jwt_middleware(mut request: Request, next: Next) -> Result<Response, AuthError> {
    // let a =	request.into_parts();
    //
    let token = extract_token(&request).ok_or(AuthError::Unauthorized)?;
    let secret = std::env::var("JWT_SECRET").expect("JWT_SECRET must be set");

    let claims = decode::<Claims>(
        &token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(map_jwt_error)?
    .claims;

    // Inject claims so handlers can extract them
    request.extensions_mut().insert(claims);
    // let res = next.run(request).await;
    // res.

    Ok(next.run(request).await)
}

pub fn extract_token(request: &Request) -> Option<String> {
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

pub fn extract_token_from_headers(headers: &HeaderMap) -> Option<String> {
    // 1. Try Authorization header: "Bearer <token>"
    if let Some(auth_header) = headers.get("Authorization") {
        if let Ok(value) = auth_header.to_str() {
            if let Some(token) = value.strip_prefix("Bearer ") {
                return Some(token.to_owned());
            }
        }
    }
    let cookie_jar: extract::CookieJar = extract::CookieJar::from_headers(headers);
    cookie_jar
        .get("access_token")
        .map(|cookie| cookie.value().to_owned())
}
