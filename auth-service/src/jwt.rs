use crate::dto::AuthResponse;
use crate::error::AuthError;
use crate::fingerprint;
use crate::model::User;
use argon2::password_hash::rand_core::OsRng;
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, SaltString},
};
use axum::extract::Request;
use axum::http::HeaderMap;
use axum_extra::extract;
use chrono::{Duration, Utc};
use cuid::cuid2;
use jsonwebtoken::Algorithm;
use jsonwebtoken::DecodingKey;
use jsonwebtoken::Validation;
use jsonwebtoken::decode;
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};

use sqlx::{Postgres, Transaction};

#[derive(Serialize, Deserialize, Debug)]
pub struct RefreshClaims {
    pub sub: String, // user id
    pub jti: String, // unique token id
    pub exp: i64,    // expiry timestamp
    pub iat: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
    #[serde(default)]
    pub status: Option<String>,
}
pub async fn issue_tokens(
    user: &User,
    transaction: &mut Transaction<'_, Postgres>,
    device: &fingerprint::DeviceInfo,
) -> anyhow::Result<AuthResponse> {
    let exp = Utc::now() + Duration::minutes(60);

    let access_token = generate_access_token_with_status(&user.id, Some(&user.status), exp.timestamp() as usize)?;

    let refresh_token = issue_refresh_token(user, transaction, device).await?;

    Ok(AuthResponse {
        access_token,
        refresh_token,
    })
}

/// Create a new refresh token for the given user
pub fn create_refresh_token(user_id: &str) -> (String, String) {
    let token_id = cuid2(); // unique ID for revocation
    let claims = RefreshClaims {
        sub: user_id.to_string(),
        jti: token_id.clone(),
        exp: (Utc::now() + Duration::days(7)).timestamp(),
        iat: (Utc::now()).timestamp(),
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(std::env::var("JWT_REFRESH_SECRET").unwrap().as_bytes()),
    )
    .unwrap();
    (token, token_id) // return token and jti to store in DB
}
/// Issue a new refresh token for the given user
pub async fn issue_refresh_token(
    user: &User,
    transaction: &mut Transaction<'_, Postgres>,
    device: &fingerprint::DeviceInfo,
) -> Result<String, AuthError> {
	    let (refresh_token, token_id) = create_refresh_token(&user.id);
    let salt = SaltString::generate(&mut OsRng);
    let token_hash = Argon2::default()
        .hash_password(refresh_token.as_bytes(), &salt)
        .map_err(|_| AuthError::Internal)?
        .to_string();

    // store in DB
    sqlx::query!(
        r#"INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at,
        device_fingerprint, user_agent, ip_address, last_used_at
        )
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"#,
        token_id,
        user.id,
        token_hash,
        Utc::now().naive_utc() + Duration::days(7),
        device.fingerprint,
        device.user_agent,
        device.ip,
        Utc::now().naive_utc(),
    )
    .execute(transaction.as_mut())
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to store refresh token in DB"
        );
        AuthError::Internal
    })?;
    Ok(refresh_token)
}

pub fn decode_jwt(token: &str, secret: &str) -> Result<RefreshClaims, jsonwebtoken::errors::Error> {
    // Decode and verify
    let decoding_key = DecodingKey::from_secret(secret.as_bytes());
    let validation = Validation::new(Algorithm::HS256);

    let token_data = decode::<RefreshClaims>(token, &decoding_key, &validation)?;
    Ok(token_data.claims)
}
pub fn decode_access_jwt(token: &str, secret: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
    // Decode and verify
    let decoding_key = DecodingKey::from_secret(secret.as_bytes());
    let validation = Validation::new(Algorithm::HS256);

    let token_data = decode::<Claims>(token, &decoding_key, &validation)?;
    Ok(token_data.claims)
}
pub fn map_jwt_error(err: jsonwebtoken::errors::Error) -> AuthError {
    match err.kind() {
        ErrorKind::ExpiredSignature => AuthError::JwtExpired,
        ErrorKind::InvalidToken => AuthError::JwtInvalid,
        ErrorKind::InvalidSignature => AuthError::JwtSignatureInvalid,
        ErrorKind::InvalidAlgorithm => AuthError::JwtInvalid,
        _ => AuthError::JwtMalformed,
    }
}

pub fn generate_access_token(user: &str, exp: usize) -> Result<String, AuthError> {
    generate_access_token_with_status(user, None, exp)
}

pub fn generate_access_token_with_status(
    user: &str,
    status: Option<&str>,
    exp: usize,
) -> Result<String, AuthError> {
    let now = chrono::Utc::now().timestamp() as usize;
    let claims = Claims {
        sub: user.to_string(),
        status: status.map(|s| s.to_string()),
        iat: now,
        exp: exp,
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(std::env::var("JWT_SECRET").unwrap().as_bytes()),
    )
    .unwrap();
    Ok(token)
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

pub async fn rotate_refresh_token(
    transacation: &mut Transaction<'_, Postgres>,
    old_jti: &str,
    user_id: &str,
    device: fingerprint::DeviceInfo,
) -> Result<String, AuthError> {
    // 1. fetch old token
    let old = sqlx::query!(
        "SELECT id, revoked FROM refresh_tokens
         WHERE id = $1 AND user_id = $2",
        old_jti,
        user_id
    )
    .fetch_optional(transacation.as_mut())
    .await
    .map_err(|_| AuthError::Internal)?
    .ok_or(AuthError::InvalidToken)?;

    // 2. reuse detection — token already revoked means it was used before
    if old.revoked {
        // someone is replaying a used token — revoke ALL sessions
        sqlx::query!(
            "UPDATE refresh_tokens SET revoked = true
             WHERE user_id = $1",
            user_id
        )
        .execute(transacation.as_mut())
        .await
        .map_err(|_| AuthError::Internal)?;

        return Err(AuthError::TokenReuseDetected);
    }

    // 3. revoke old token
    sqlx::query!(
        "UPDATE refresh_tokens SET revoked = true
         WHERE id = $1",
        old_jti
    )
    .execute(transacation.as_mut())
    .await
    .map_err(|_| AuthError::Internal)?;

    // 4. issue new token
    let expires_at = chrono::Utc::now() + chrono::Duration::days(7);

    let (new_token, new_jti) = create_refresh_token(user_id);

    // 5. hash and store new token
    let salt = SaltString::generate(&mut OsRng);
    let token_hash = Argon2::default()
        .hash_password(new_token.as_bytes(), &salt)
        .map_err(|_| AuthError::Internal)?
        .to_string();

    sqlx::query!(
        "INSERT INTO refresh_tokens
         (id, user_id, token_hash, expires_at, previous_token_id, device_fingerprint, user_agent, ip_address)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        new_jti,
        user_id,
        token_hash,
        expires_at.naive_utc(),
        old_jti,
        device.fingerprint,
        device.user_agent,
        device.ip,
    )
    .execute(transacation.as_mut())
    .await
    .map_err(|_| AuthError::Internal)?;

    Ok(new_token)
}
