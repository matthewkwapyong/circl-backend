use crate::dto::{LoginRequest, SessionResponse, SessionUser};
use crate::error::AuthError;
use crate::fingerprint;
use crate::jwt::{self, Claims, map_jwt_error};
use crate::state::AppState;
use crate::{
    db,
    dto::{self, Response},
    model::User,
};

use axum::extract::Query;
use axum::{
    Extension, Json,
    extract::{self, Path, State},
    http::StatusCode,
    response::{IntoResponse, Redirect},
};
use oauth2::{AuthorizationCode, CsrfToken, Scope};

use serde_json::json;

use crate::model::GoogleUserInfo;
use argon2::PasswordVerifier;
use bcrypt::{hash, verify};
use cuid::cuid2;
use oauth2;
use oauth2::TokenResponse;
use once_cell::sync::Lazy;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use tokio::task;
use tracing::error;
pub static OAUTH_STATE_STORE: Lazy<Mutex<HashSet<String>>> =
    Lazy::new(|| Mutex::new(HashSet::new()));

pub fn store_state(state: String) {
    OAUTH_STATE_STORE.lock().unwrap().insert(state);
}

pub fn consume_state(state: &str) -> bool {
    OAUTH_STATE_STORE.lock().unwrap().remove(state)
}

struct HeaderExtractor<'a>(&'a axum::http::HeaderMap);
impl<'a> opentelemetry::propagation::Extractor for HeaderExtractor<'a> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|v| v.to_str().ok())
    }
    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(|k| k.as_str()).collect()
    }
}

#[tracing::instrument(skip(state, headers, body))]
pub async fn create_user(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    extract::Json(body): Json<dto::RegisterRequest>,
) -> Result<impl IntoResponse, AuthError> {
    use tracing_opentelemetry::OpenTelemetrySpanExt;
    let parent_cx = opentelemetry::global::get_text_map_propagator(|propagator| {
        propagator.extract(&HeaderExtractor(&headers))
    });
    tracing::Span::current().set_parent(parent_cx);

    let mut transaction = state.db.begin().await.map_err(|_| AuthError::Internal)?;
    let device = fingerprint::extract_device_info(headers, state.config.trust_proxy);
    let password_hash = task::spawn_blocking(move || hash(&body.password, 12))
        .await
        .map_err(|_| AuthError::Internal)? // spawn_blocking panicked
        .map_err(|_| AuthError::Internal)?; // bcrypt failed
    let user_id = cuid2();
    let user = User {
        id: user_id.clone(),
        firstname: Some(body.firstname),
        lastname: Some(body.lastname),
        username: None,
        email: body.email,
        has_profile_picture: false,
        status: String::from("active"),
        email_verified: false,
        password_hash: password_hash,
        created_at: chrono::Utc::now().naive_utc(),
        updated_at: chrono::Utc::now().naive_utc(),
    };
    match db::query_create_user(&mut *transaction, user).await {
        Ok(user) => {
            let token = db::create_email_verification_token(&mut transaction, &user_id)
                .await
                .map_err(|e| {
                    error!(
                        error = %e,
                        "Failed to create email verification token"
                    );
                    AuthError::Internal
                })?;
            let tokens = jwt::issue_tokens(&user, &mut transaction, &device)
                .await
                .map_err(|e| {
                    error!(
                        error = %e,
                        "Failed to issue tokens"
                    );
                    AuthError::Internal
                })?;

            transaction
                .commit()
                .await
                .map_err(|_| AuthError::Internal)?;
            //Email
            let event = shared::events::AppEvent::EmailVerificationRequested {
                event_id: cuid::cuid2(),
                username: user.username,
                email: user.email,
                user_id: user.id,
                token: token,
            };
            state
                .amqp
                .basic_publish(
                    "app.events",                   // exchange
                    "email.verification_requested", // routing key
                    lapin::options::BasicPublishOptions::default(),
                    serde_json::to_vec(&event)
                        .map_err(|_| AuthError::Internal)?
                        .as_ref(),
                    lapin::BasicProperties::default()
                        .with_content_type("application/json".into())
                        .with_delivery_mode(2), // persistent
                )
                .await
                .map_err(|_| AuthError::Internal)?;

            Ok((StatusCode::CREATED, Json(tokens)))
        }
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("23505") => {
            match e.constraint() {
                Some("users_email_key") => Err(AuthError::EmailTaken),
                Some("users_username_key") => Err(AuthError::UsernameTaken),
                _ => Err(AuthError::Internal),
            }
        }
        Err(_) => Err(AuthError::Internal),
    }
}

pub async fn verify_email<'a>(
    State(state): State<Arc<AppState>>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Response<'a>>, AuthError> {
    let token = params.get("token").ok_or(AuthError::InvalidToken)?;
    if db::verify_email_token(&state.db, token)
        .await
        .map_err(|e| {
            error!(
                error = %e,
                "Failed to verify email verification token"
            );
            AuthError::Internal
        })?
    {
        Ok(Json(Response {
            status: "success",
            message: "Email verified. You can now login.",
        }))
    } else {
        Err(AuthError::InvalidToken)
    }
}
// Json<Response<'a>>
#[tracing::instrument(skip(state, headers, body))]
pub async fn login<'a>(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    extract::Json(body): Json<LoginRequest>,
) -> Result<impl IntoResponse, AuthError> {
    use tracing_opentelemetry::OpenTelemetrySpanExt;
    let parent_cx = opentelemetry::global::get_text_map_propagator(|propagator| {
        propagator.extract(&HeaderExtractor(&headers))
    });
    tracing::Span::current().set_parent(parent_cx);

    let device = fingerprint::extract_device_info(headers, state.config.trust_proxy);
    let mut transaction = state.db.begin().await.map_err(|_| AuthError::Internal)?;
    // db::get_user_by_email(&pool, &body.email).await.unwrap();
    match db::get_user_by_email(&state.db, &body.email).await {
        Ok(user) => match user {
            Some(user) => {
                let password = body.password.clone();
                let password_hash = user.password_hash.clone();
                let password_match =
                    task::spawn_blocking(move || verify(&password, &password_hash))
                        .await
                        .map_err(|_| AuthError::Internal)?
                        .map_err(|_| AuthError::InvalidCredentials)?;

                if !password_match {
                    return Err(AuthError::InvalidCredentials);
                }
                // if user.status == "suspended" {
                //     return Err(AuthError::UserSuspended);
                // }
                // if !user.email_verified {
                //     return Err(AuthError::EmailNotVerified);
                // }

                let token = jwt::issue_tokens(&user, &mut transaction, &device)
                    .await
                    .map_err(|_| AuthError::Internal)?;

                // let cookie = format!(
                //     "refresh_token={}; HttpOnly; SameSite=Lax; Path=/auth/refresh",
                //     token.refresh_token
                // );
                // let headers = axum::response::AppendHeaders([(
                //     axum::http::header::SET_COOKIE,
                //     cookie.clone(),
                // )]);
                // Ok((headers, Redirect::to("http://localhost:4000/auth/callback")))
                transaction.commit().await.map_err(|e| {
                    error!(
                        error = %e,
                        "Failed to commit transaction"
                    );
                    AuthError::Internal
                })?;
                return Ok((
                    // headers,
                    Json(token),
                ));
            }
            None => return Err(AuthError::InvalidCredentials),
        },
        Err(_) => Err(AuthError::Internal),
    }
}

use redis::AsyncCommands;

pub async fn oauth_login(
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AuthError> {
    let client = crate::oauth::google_oauth_client().unwrap();

    let (auth_url, csrf_state) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("openid".into()))
        .add_scope(Scope::new("email".into()))
        .add_scope(Scope::new("profile".into()))
        .url();

    let mut redis_con = state.redis.clone();
    let key = format!("oauth_state:{}", csrf_state.secret());
    let _: () = redis_con.set_ex(key, "1", 600).await.map_err(|e| {
        error!(error = %e, "Failed to store oauth state in redis");
        AuthError::Internal
    })?;

    Ok(Redirect::to(auth_url.as_ref()))
}

#[derive(Deserialize)]
pub struct OAuthCallbackQuery {
    pub code: String,
    pub state: String,
}

pub async fn oauth_callback(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Query(query): Query<OAuthCallbackQuery>,
) -> Result<impl IntoResponse, AuthError> {
    let mut transaction = state.db.begin().await.map_err(|_| AuthError::Internal)?;
    let device = fingerprint::extract_device_info(headers, state.config.trust_proxy);

    let mut redis_con = state.redis.clone();
    let key = format!("oauth_state:{}", query.state);
    let deleted: usize = redis_con.del(key).await.unwrap_or(0);
    if deleted == 0 {
        return Err(AuthError::OAuthStateInvalid);
    }

    let oauth_client = crate::oauth::google_oauth_client().unwrap();

    let client = oauth2::reqwest::Client::new();
    let token = match oauth_client
        .exchange_code(AuthorizationCode::new(query.code))
        .request_async(&client)
        .await
    {
        Ok(token) => token,
        Err(_) => {
            return Err(AuthError::OAuthCodeExchangeFailed);
        }
    };

    let oauth_user_info = match reqwest::Client::new()
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(token.access_token().secret())
        .send()
        .await
    {
        Ok(resp) => match resp.json::<GoogleUserInfo>().await {
            Ok(profile) => profile,
            Err(_) => {
                return Err(AuthError::OAuthUserInfoFailed);
            }
        },
        Err(_) => {
            return Err(AuthError::OAuthProviderError);
        }
    };

    let user_exists = db::find_user_by_oauth(&state.db, "google", &oauth_user_info.sub)
        .await
        .map_err(|e| {
            error!(
                error = %e,
                "Failed to check if oauth user exists"
            );
            AuthError::Internal
        })?;
    let user = match user_exists {
        Some(oauth_user) => oauth_user,
        None => {
            let u = if let Some(existing) = db::get_user_by_email(&state.db, &oauth_user_info.email)
                .await
                .map_err(|e| {
                    error!(
                        error = %e,
                        "Failed to get user by email"
                    );
                    AuthError::Internal
                })? {
                existing
            } else {
                let new_user_id = cuid2();
                db::query_create_user(
                    &mut *transaction,
                    User {
                        id: new_user_id,
                        firstname: oauth_user_info.name.clone(),
                        lastname: oauth_user_info.name.clone(),
                        email: oauth_user_info.email.clone(),
                        password_hash: "".to_string(),
                        username: None,
                        has_profile_picture: false,
                        status: "active".to_string(),
                        email_verified: true,
                        created_at: chrono::Utc::now().naive_utc(),
                        updated_at: chrono::Utc::now().naive_utc(),
                    },
                )
                .await
                .map_err(|e| {
                    error!(
                        error = %e,
                        "Failed to create user"
                    );
                    AuthError::Internal
                })?
            };
            db::link_oauth_identity(
                &mut *transaction,
                &u.id,
                "google",
                &oauth_user_info.sub,
                Some(&oauth_user_info.email.clone()),
            )
            .await
            .map_err(|e| {
                error!(
                    error = %e,
                    "Failed to link oauth identity"
                );
                AuthError::Internal
            })?;
            u
        }
    };
    let token = jwt::issue_tokens(&user, &mut transaction, &device)
        .await
        .map_err(|e| {
            error!(
                error = %e,
                "Failed to issue jwt token"
            );
            AuthError::Internal
        })?;

    transaction.commit().await.map_err(|e| {
        error!(
            error = %e,
            "Failed to commit transaction"
        );
        AuthError::Internal
    })?;

    // let cookie = format!(
    //     "refresh_token={}; HttpOnly; Secure; SameSite=Lax; Path=/refresh",
    //     token.refresh_token
    // );
    // let headers = axum::response::AppendHeaders([(axum::http::header::SET_COOKIE, cookie.clone())]);
    //

    // Ok((headers, Redirect::to("http://localhost:4000/callback")))

    Ok(Json(token))
}

pub async fn verify_refresh(
    State(state): State<Arc<AppState>>,
    // jar: CookieJar,
    headers: axum::http::HeaderMap,
) -> Result<Json<SessionResponse>, AuthError> {
    let mut transaction = state.db.begin().await.map_err(|_| AuthError::Internal)?;
    let refresh_token =
        jwt::extract_refresh_token_from_headers(&headers).ok_or(AuthError::InvalidToken)?;

    let device = fingerprint::extract_device_info(headers, state.config.trust_proxy);

    let claims =
        jwt::decode_jwt(&refresh_token, &state.config.jwt_refresh_secret).map_err(map_jwt_error)?;

    let old = sqlx::query!(
        r#"
        SELECT  id, revoked, expires_at, token_hash, device_fingerprint
        FROM refresh_tokens
        WHERE id = $1 AND user_id = $2
        "#,
        claims.jti,
        claims.sub
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to get refresh_tokens"
        );
        AuthError::Internal
    })?
    .ok_or(AuthError::InvalidToken)?;

    if old.revoked {
        sqlx::query!(
            r#"
                UPDATE refresh_tokens
                SET revoked = true
                WHERE user_id = $1
                "#,
            claims.sub
        )
        .execute(&mut *transaction)
        .await
        .map_err(|_| AuthError::Internal)?;

        return Err(AuthError::TokenReuseDetected);
    }
    if old.expires_at < chrono::Utc::now().naive_utc() {
        return Err(AuthError::ExpiredToken);
    }
    // Verify the refresh token against the stored hash
    let parsed_hash = argon2::password_hash::PasswordHash::new(&old.token_hash)
        .map_err(|_| AuthError::Internal)?;

    argon2::Argon2::default()
        .verify_password(refresh_token.as_bytes(), &parsed_hash)
        .map_err(|_| AuthError::InvalidToken)?;

    if old.device_fingerprint.as_deref() != Some(&device.fingerprint) {
        tracing::warn!(
            user_id = %claims.sub,
            "Device fingerprint mismatch on refresh"
        );
        // soft check for now — log and continue
    }

    let new_token = jwt::rotate_refresh_token(&mut transaction, &claims.jti, &claims.sub, device)
        .await
        .map_err(|_| AuthError::Internal)?;

    let user = db::get_user_auth(&state.db, &claims.sub)
        .await
        .map_err(|_| AuthError::Internal)?;

    let access_token = jwt::generate_access_token(
        &claims.sub,
        (chrono::Utc::now() + chrono::Duration::minutes(15)).timestamp() as usize,
    )?;
    transaction.commit().await.map_err(|e| {
        error!(
            error = %e,
            "Failed to commit transaction"
        );
        AuthError::Internal
    })?;
    Ok(Json(SessionResponse {
        refresh_token: Some(new_token),
        access_token: access_token,
        user: user,
    }))
}

pub async fn verify_session(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, AuthError> {
    let auth_header = headers
        .get(axum::http::header::AUTHORIZATION)
        .ok_or(AuthError::InvalidToken)?
        .to_str()
        .map_err(|_| AuthError::InvalidToken)?;

    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or(AuthError::InvalidToken)?;

    let claims = jwt::decode_access_jwt(token, &std::env::var("JWT_SECRET").unwrap())
        .map_err(map_jwt_error)?;

    return match db::get_user_auth(&state.db, &claims.sub)
        .await
        .map_err(|e| {
            error!(
                error = %e,
                "Failed to get user auth"
            );
            AuthError::Internal
        })? {
        Some(user) => return Ok(Json(user)),
        None => Err(AuthError::Unauthorized),
    };
}

#[axum::debug_handler]
pub async fn complete_username(
    State(state): State<Arc<AppState>>,
    // headers: axum::http::HeaderMap,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<dto::CompleteUsernameDto>,
) -> Result<impl IntoResponse, AuthError> {
    // let auth_header = headers
    //     .get(axum::http::header::AUTHORIZATION)
    //     .ok_or(AuthError::InvalidToken)?
    //     .to_str()
    //     .map_err(|_| AuthError::InvalidToken)?;

    // let token = auth_header
    //     .strip_prefix("Bearer ")
    //     .ok_or(AuthError::InvalidToken)?;

    // let claims = jwt::decode_access_jwt(token, &std::env::var("JWT_SECRET").unwrap())
    //     .map_err(map_jwt_error)?;

    let username = payload.username.trim();
    // 3️⃣ Validate username
    if username.is_empty() || username.len() < 3 || username.len() > 30 {
        return Err(AuthError::UsernameTaken);
    }
    if !username
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        return Err(AuthError::UsernameTaken);
    }

    // let exists = sqlx::query_scalar!("SELECT 1 FROM users WHERE username = $1", username)
    //     .fetch_optional(&state.db)
    //     .await
    //     .map_err(|_| AuthError::Internal)?
    //     .is_some();
    // if exists {
    //     return Err(AuthError::UsernameTaken);
    // }
    // 5️⃣ Update user record
    sqlx::query!(
        "UPDATE users SET username = $1 WHERE id = $2",
        username,
        claims.sub
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(db_err) = e {
            if db_err.constraint() == Some("users_username_key") {
                return AuthError::UsernameTaken;
            }
        }
        AuthError::Internal
    })?;

    // Fetch updated user
    let user = db::get_user_auth(&state.db, &claims.sub)
        .await
        .map_err(|_| AuthError::Internal)?
        .ok_or(AuthError::Unauthorized)?;

    let message = json!({
        "success": true,
        "user": user
    });
    Ok(Json(message))
}

pub async fn logout(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<&'static str>, AuthError> {
    let refresh_token =
        jwt::extract_refresh_token_from_headers(&headers).ok_or(AuthError::InvalidToken)?;
    let claims = jwt::decode_jwt(&refresh_token, &state.config.jwt_refresh_secret);
    let claims = claims.map_err(map_jwt_error)?;

    sqlx::query!(
        "UPDATE refresh_tokens set revoked = TRUE where id = $1 AND user_id = $2",
        claims.jti,
        claims.sub
    )
    .execute(&state.db)
    .await
    .map_err(|_| AuthError::Internal)?;

    Ok(Json("logged out"))
}
pub async fn resend_verification_email(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, AuthError> {
    let mut transaction = state.db.begin().await.map_err(|e| {
        error!(
            error = %e,
            "Failed start transaction"
        );
        AuthError::Internal
    })?;
    let access_token = jwt::extract_token_from_headers(&headers).ok_or(AuthError::InvalidToken)?;

    let claims = jwt::decode_access_jwt(&access_token, &state.config.jwt_access_secret)
        .map_err(|_| AuthError::Internal)?;

    let user = sqlx::query!(
        "SELECT id, email,username, email_verified FROM users WHERE id = $1",
        claims.sub,
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|_| AuthError::Internal)?
    .ok_or(AuthError::InvalidToken)?;

    if user.email_verified {
        return Err(AuthError::EmailAlreadyVerified);
    }

    sqlx::query!(
        "UPDATE user_tokens set used = true WHERE user_id = $1 AND token_type = 'email_verification' AND used = false ",
            claims.sub
    )
    .execute(&mut *transaction)
    .await
    .map_err(|e| {
        error!(
            error = %e,
            "Failed update user_tokens"
        );
        AuthError::Internal
    })?;

    let token = db::create_email_verification_token(&mut transaction, &claims.sub)
        .await
        .map_err(|e| {
            error!(
                error = %e,
                "Failed to create email verification token"
            );
            AuthError::Internal
        })?;
    transaction.commit().await.map_err(|e| {
        error!(
            error = %e,
            "Failed to commit transaction"
        );
        AuthError::Internal
    })?;

    let event = shared::events::AppEvent::EmailVerificationRequested {
        event_id: cuid::cuid2(),
        user_id: user.id,
        username: user.username,
        email: user.email,
        token: token,
    };
    state
        .amqp
        .basic_publish(
            "app.events",                   // exchange
            "email.verification_requested", // routing key
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&event)
                .map_err(|_| AuthError::Internal)?
                .as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2), // persistent
        )
        .await
        .map_err(|_| AuthError::Internal)?;

    // tracing::info!(
    //     user_id = %user.id,
    //     email = %user.email,
    //     "Verification email requested"
    // );

    Ok(Json(json!({
        "success":true,
    })))
}

pub async fn password_reset_request(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<dto::PasswordResetRequestDto>,
) -> Result<impl IntoResponse, AuthError> {
    let email = payload.email;

    let user = sqlx::query!("SELECT id,email FROM users WHERE email = $1", email)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| {
            error!(
                error = %e,
                "Failed to fetch user"
            );
            AuthError::Internal
        })?;
    let Some(user) = user else {
        // return success anyway — don't reveal if email exists
        return Ok(Json("if that email exists you will receive a reset link"));
    };
    let mut transaction = state.db.begin().await.map_err(|e| {
        error!(
            error = %e,
            "Failed to begin transaction"
        );
        AuthError::Internal
    })?;

    sqlx::query!(
        r#"
           UPDATE user_tokens SET used = true
           WHERE user_id = $1
           AND token_type = 'password_reset'
           AND used = false
           "#,
        user.id,
    )
    .execute(&mut *transaction)
    .await
    .map_err(|_| AuthError::Internal)?;

    let token = cuid2();

    sqlx::query!(
        r#"
           INSERT INTO user_tokens (id,user_id, token, token_type,expires_at)
           VALUES ($1, $2, $3,'password_reset', now() + interval '1 hour')
           "#,
        cuid2(),
        user.id,
        token,
    )
    .execute(&mut *transaction)
    .await
    .map_err(|e| {
        error!(
            error = %e,
            "Failed to Insert password reset token"
        );
        AuthError::Internal
    })?;

    transaction.commit().await.map_err(|e| {
        error!(
            error = %e,
            "Failed to commit transaction"
        );
        AuthError::Internal
    })?;

    let event = shared::events::AppEvent::PasswordResetRequested {
        event_id: cuid::cuid2(),
        user_id: user.id,
        email: user.email,
        token: token,
    };
    state
        .amqp
        .basic_publish(
            "app.events",
            "email.password_reset_requested",
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&event)
                .map_err(|_| AuthError::Internal)?
                .as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2),
        )
        .await
        .map_err(|_| AuthError::Internal)?;

    Ok(Json("if that email exists you will receive a reset link"))
}
pub async fn password_reset(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<dto::PasswordResetConfirmDto>,
) -> Result<impl IntoResponse, AuthError> {
    let mut transaction = state.db.begin().await.map_err(|e| {
        error!(
            error = %e,
            "Failed to begin transaction"
        );
        AuthError::Internal
    })?;

    let user_id = sqlx::query!(
        r#"
           SELECT user_id FROM user_tokens
           WHERE token = $1
           AND token_type = 'password_reset'
           AND used = false
           AND expires_at > NOW()
           "#,
        payload.token,
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|_| AuthError::Internal)?;

    let Some(user_id) = user_id else {
        // return success anyway — don't reveal if email exists
        return Err(AuthError::InvalidToken);
    };
    let user_id = user_id.user_id;

    sqlx::query!(
        r#"
           UPDATE user_tokens SET used = true
           WHERE token = $1
           AND token_type = 'password_reset'
           AND used = false
           "#,
        payload.token,
    )
    .execute(&mut *transaction)
    .await
    .map_err(|_| AuthError::Internal)?;

    let password_hash = task::spawn_blocking(move || hash(payload.new_password, 12))
        .await
        .map_err(|_| AuthError::Internal)? // spawn_blocking panicked
        .map_err(|_| AuthError::Internal)?;

    sqlx::query!(
        r#"
           UPDATE users SET password_hash = $1
           WHERE id = $2
           "#,
        password_hash,
        user_id,
    )
    .execute(&mut *transaction)
    .await
    .map_err(|_| AuthError::Internal)?;

    transaction.commit().await.map_err(|e| {
        error!(
            error = %e,
            "Failed to commit transaction"
        );
        AuthError::Internal
    })?;
    Ok("Password reset successfully")
}

pub async fn get_user_internal(
    State(state): State<Arc<AppState>>,
    Path(user_id): Path<String>,
    headers: axum::http::HeaderMap,
) -> Result<Json<dto::InternalUserDto>, AuthError> {
    // verify internal secret
    let secret = headers
        .get("x-internal-secret")
        .and_then(|v| v.to_str().ok())
        .ok_or(AuthError::Forbidden)?;

    if secret != state.config.internal_secret {
        return Err(AuthError::Forbidden);
    }

    let user = sqlx::query_as!(
        dto::InternalUserDto,
        "SELECT id, username, email FROM users WHERE id = $1",
        user_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed fetch user by id"
        );
        AuthError::Internal
    })?
    .ok_or(AuthError::NotFound)?;

    Ok(Json(user))
}

pub async fn get_user_internal_full(
    State(state): State<Arc<AppState>>,
    Path(user_id): Path<String>,
    headers: axum::http::HeaderMap,
) -> Result<Json<dto::InternalUserFullDto>, AuthError> {
    // verify internal secret
    let secret = headers
        .get("x-internal-secret")
        .and_then(|v| v.to_str().ok())
        .ok_or(AuthError::Forbidden)?;

    if secret != state.config.internal_secret {
        return Err(AuthError::Forbidden);
    }

    let user = sqlx::query_as!(
        dto::InternalUserFullDto,
        "SELECT id, firstname, lastname, username, email FROM users WHERE id = $1",
        user_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed fetch full user by id"
        );
        AuthError::Internal
    })?
    .ok_or(AuthError::NotFound)?;

    Ok(Json(user))
}

pub async fn get_batch_user_internal(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    extract::Json(body): Json<dto::InternalUserDtoBatchRequest>,
) -> Result<Json<Vec<dto::InternalUserDto>>, AuthError> {
    // verify internal secret
    let secret = headers
        .get("x-internal-secret")
        .and_then(|v| v.to_str().ok())
        .ok_or(AuthError::Forbidden)?;

    if secret != state.config.internal_secret {
        return Err(AuthError::Forbidden);
    }

    let user = sqlx::query_as!(
        dto::InternalUserDto,
        "SELECT id, username, email FROM users WHERE id = ANY($1)",
        &body.users[..]
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        error!(
            error = %e,
            "Failed get batch users"
        );
        AuthError::Internal
    })?;
    Ok(Json(user))
}

pub async fn verify_access_token(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    let access_token = jwt::extract_token_from_headers(&headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let claims =
        jwt::decode_access_jwt(&access_token, &state.config.jwt_access_secret).map_err(|e| {
            error!(e=%e, "decode error");
            StatusCode::UNAUTHORIZED
        })?;
    Ok(Json(claims))
}

#[axum::debug_handler]
pub async fn get_admin_metrics(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
) -> Result<impl IntoResponse, AuthError> {
    let metrics = db::get_admin_metrics(&state.db)
        .await
        .map_err(|e| {
            error!(error = %e, "Failed to fetch admin metrics");
            AuthError::Internal
        })?;

    Ok(Json(metrics))
}

#[derive(serde::Deserialize)]
pub struct AdminUsersQuery {
    pub search: Option<String>,
}

#[axum::debug_handler]
pub async fn get_admin_users(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
    Query(query): Query<AdminUsersQuery>,
) -> Result<impl IntoResponse, AuthError> {
    let users = db::get_admin_users(&state.db, query.search.as_deref())
        .await
        .map_err(|e| {
            error!(error = %e, "Failed to fetch admin users");
            AuthError::Internal
        })?;

    Ok(Json(users))
}

#[axum::debug_handler]
pub async fn update_user_status(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
    Path(user_id): Path<String>,
    Json(payload): Json<dto::UpdateUserStatusDto>,
) -> Result<impl IntoResponse, AuthError> {
    if payload.status != "active" && payload.status != "suspended" {
        return Err(AuthError::Internal);
    }

    let updated = db::update_user_status(&state.db, &user_id, &payload.status)
        .await
        .map_err(|e| {
            error!(error = %e, "Failed to update user status");
            AuthError::Internal
        })?;

    if updated {
        let routing_key = if payload.status == "suspended" {
            "user.suspended"
        } else {
            "user.unsuspended"
        };

        let event = serde_json::json!({
            "event_id": cuid::cuid2(),
            "user_id": user_id,
            "status": payload.status,
        });

        let _ = state
            .amqp
            .basic_publish(
                "app.events",
                routing_key,
                lapin::options::BasicPublishOptions::default(),
                serde_json::to_vec(&event).unwrap().as_ref(),
                lapin::BasicProperties::default()
                    .with_content_type("application/json".into())
                    .with_delivery_mode(2),
            )
            .await;

        Ok(StatusCode::OK)
    } else {
        Err(AuthError::NotFound)
    }
}
