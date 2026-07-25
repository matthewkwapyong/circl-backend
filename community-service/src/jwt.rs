use axum::extract::Request;
use axum::http::HeaderMap;
use axum_extra::extract;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
    #[serde(default)]
    pub status: Option<String>,
}

impl Claims {
    pub fn ensure_active(&self) -> Result<(), crate::CommunityError> {
        if self.status.as_deref() == Some("suspended") {
            return Err(crate::CommunityError::UserSuspended);
        }
        Ok(())
    }
}

pub fn decode_access_jwt(token: &str, secret: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
    // Decode and verify
    let decoding_key = DecodingKey::from_secret(secret.as_bytes());
    let validation = Validation::new(Algorithm::HS256);

    let token_data = decode::<Claims>(token, &decoding_key, &validation)?;
    Ok(token_data.claims)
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
pub fn extract_refresh_token_from_headers(headers: &HeaderMap) -> Option<String> {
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
        .get("refresh_token")
        .map(|cookie| cookie.value().to_owned())
}
