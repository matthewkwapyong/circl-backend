use crate::auth::dto::{LoginRequest, SessionResponse, SessionUser};
use crate::auth::error::AuthError;
use crate::auth::jwt::{self, Claims, map_jwt_error};
use crate::auth::{
    db,
    dto::{self, Response},
    model::User,
};
use crate::state::{AppState};

use axum::extract::Query;
use axum::{
    Extension, Json,
    extract::{self, State},
    http::StatusCode,
    response::{IntoResponse, Redirect},
};
use oauth2::{AuthorizationCode, CsrfToken, Scope};

use crate::auth::model::GoogleUserInfo;
use bcrypt::{hash, verify};
use cuid::cuid2;
use oauth2;
use oauth2::TokenResponse;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{Arc,Mutex};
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
pub async fn create_user(
    State(state): State<Arc<AppState>>,
    extract::Json(body): Json<dto::RegisterRequest>,
) -> Result<impl IntoResponse, AuthError> {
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
        status: String::from("active"),
        email_verified: false,
        password_hash: password_hash,
        created_at: chrono::Utc::now().naive_utc(),
        updated_at: chrono::Utc::now().naive_utc(),
    };

    match db::query_create_user(&state.db, user).await {
        Ok(_) => {
            let token = db::create_email_verification_token(&state.db, &user_id)
                .await
                .map_err(|e| {
                    error!(
                        error = %e,
                        "Failed to create email verification token"
                    );
                    AuthError::Internal
                })?;

            //Email
            println!("Send email {}", token);
            Ok((
                StatusCode::CREATED,
                Json(Response {
                    status: "success",
                    message: "Registration successful! Please check your email to verify your account.",
                }),
            ))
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
pub async fn login<'a>(
    State(state): State<Arc<AppState>>,
    extract::Json(body): Json<LoginRequest>,
) -> Result<impl IntoResponse, AuthError> {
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
                if !user.email_verified {
                    return Err(AuthError::EmailNotVerified);
                }

                let token = jwt::issue_tokens(&user, &state.db)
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

pub async fn oauth_login() -> impl IntoResponse {
    let client = crate::auth::oauth::google_oauth_client().unwrap();

    let (auth_url, csrf_state) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("openid".into()))
        .add_scope(Scope::new("email".into()))
        .add_scope(Scope::new("profile".into()))
        .url();

    // ⚠️ TEMP: log state (next phase we store it properly)
    println!("OAuth state: {}", csrf_state.secret());
    store_state(csrf_state.secret().to_string());
    println!("{}", auth_url.as_ref());
    Redirect::to(auth_url.as_ref())
}

#[derive(Deserialize)]
pub struct OAuthCallbackQuery {
    pub code: String,
    pub state: String,
}

pub async fn oauth_callback(
    State(state): State<Arc<AppState>>,
    Query(query): Query<OAuthCallbackQuery>,
) -> Result<impl IntoResponse, AuthError> {
    if !consume_state(&query.state) {
        return Err(AuthError::OAuthStateInvalid);
    }

    let oauth_client = crate::auth::oauth::google_oauth_client().unwrap();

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
                println!("hre123");
                existing
            } else {
                let new_user_id = cuid2();
                db::query_create_user(
                    &state.db,
                    User {
                        id: new_user_id,
                        firstname: oauth_user_info.name.clone(),
                        lastname: oauth_user_info.name.clone(),
                        email: oauth_user_info.email.clone(),
                        password_hash: "".to_string(),
                        username: None,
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
                &state.db,
                &u.id,
                "google",
                &oauth_user_info.sub,
                Some(&oauth_user_info.email.clone()),
            )
            .await;
            u
        }
    };
    let token = jwt::issue_tokens(&user, &state.db).await.map_err(|e| {
        error!(
            error = %e,
            "Failed to issue jwt token"
        );
        AuthError::Internal
    })?;

    let cookie = format!(
        "refresh_token={}; HttpOnly; Secure; SameSite=Lax; Path=/refresh",
        token.refresh_token
    );
    let headers = axum::response::AppendHeaders([(axum::http::header::SET_COOKIE, cookie.clone())]);
    Ok((headers, Redirect::to("http://localhost:4000/callback")))
    
    // Ok(Json(token))
}

pub async fn verify_refresh(
    State(state): State<Arc<AppState>>,
    // jar: CookieJar,
    headers: axum::http::HeaderMap,
) -> Result<Json<SessionResponse>, AuthError> {
    let refresh_token =
        jwt::extract_refresh_token_from_headers(&headers).ok_or(AuthError::InvalidToken)?;

    let claims = jwt::decode_jwt(
        &refresh_token,
        &std::env::var("JWT_REFRESH_SECRET").unwrap(),
    )
    .map_err(map_jwt_error)?;

    let old = sqlx::query!(
        r#"
              SELECT id,token_hash, revoked, expires_at
              FROM refresh_tokens
              WHERE id = $1 AND user_id = $2
        "#,
        claims.jti,
        claims.sub
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|_| AuthError::Internal)?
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
        .execute(&state.db)
        .await
        .map_err(|_| AuthError::Internal)?;

        return Err(AuthError::TokenReuseDetected);
    }

    if old.expires_at < chrono::Utc::now().naive_utc() {
        return Err(AuthError::ExpiredToken);
    }

    let new_token = jwt::rotate_refresh_token(&state.db, &claims.jti, &claims.sub)
        .await
        .map_err(|_| AuthError::Internal)?;

    let user = db::get_user_auth(&state.db, &claims.sub)
        .await
        .map_err(|_| AuthError::Internal)?;

    let access_token = jwt::generate_access_token(
        &claims.sub,
        (chrono::Utc::now() + chrono::Duration::minutes(15)).timestamp() as usize,
    )?;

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

#[derive(Deserialize, Serialize)]
pub struct CompleteUsernameDto {
    pub username: String,
}
#[axum::debug_handler]
pub async fn complete_username(
    State(state): State<Arc<AppState>>,
    // headers: axum::http::HeaderMap,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<CompleteUsernameDto>,
) -> Result<Json<dto::SessionUser>, AuthError> {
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

    let exists = sqlx::query_scalar!("SELECT 1 FROM users WHERE username = $1", username)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AuthError::Internal)?
        .is_some();
    if exists {
        return Err(AuthError::UsernameTaken);
    }
    // 5️⃣ Update user record
    sqlx::query!(
        "UPDATE users SET username = $1 WHERE id = $2",
        username,
        claims.sub
    )
    .execute(&state.db)
    .await
    .map_err(|_| AuthError::Internal)?;

    // Fetch updated user
    let user = sqlx::query_as!(
        SessionUser,
        "SELECT id, email,firstname,lastname,email_verified, username FROM users WHERE id = $1",
        claims.sub
    )
    .fetch_one(&state.db)
    .await
    .map_err(|_| AuthError::Internal)?;

    Ok(Json(user))
}
