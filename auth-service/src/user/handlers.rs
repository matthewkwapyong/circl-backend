use axum::{
    extract::{Extension, Multipart, State, Path},
    Json,
};
use std::sync::Arc;
use crate::{
    error::AuthError,
    jwt::Claims,
    state::AppState,
};
use super::dto::{UpdateProfileRequest, UserProfileResponse};
use super::image::{upload_profile_image, delete_profile_image};

pub async fn get_user_by_id(
    State(state): State<Arc<AppState>>,
    Path(user_id): Path<String>,
) -> Result<Json<UserProfileResponse>, AuthError> {
    let user_row = sqlx::query!(
        "SELECT id, firstname, lastname, email, username, has_profile_picture, created_at FROM users WHERE id = $1",
        user_id
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch user profile");
        AuthError::NotFound
    })?;

    Ok(Json(UserProfileResponse {
        id: user_row.id,
        firstname: user_row.firstname,
        lastname: user_row.lastname,
        email: user_row.email,
        username: user_row.username,
        has_profile_picture: user_row.has_profile_picture,
        created_at: user_row.created_at,
    }))
}

pub async fn get_profile(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<UserProfileResponse>, AuthError> {
    let user_row = sqlx::query!(
        "SELECT id, firstname, lastname, email, username, has_profile_picture, created_at FROM users WHERE id = $1",
        claims.sub
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch user profile");
        AuthError::NotFound
    })?;

    Ok(Json(UserProfileResponse {
        id: user_row.id,
        firstname: user_row.firstname,
        lastname: user_row.lastname,
        email: user_row.email,
        username: user_row.username,
        has_profile_picture: user_row.has_profile_picture,
        created_at: user_row.created_at,
    }))
}

pub async fn update_profile(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<UpdateProfileRequest>,
) -> Result<Json<UserProfileResponse>, AuthError> {
    if let Some(username) = &payload.username {
        let existing = sqlx::query!(
            "SELECT id FROM users WHERE username = $1 AND id != $2",
            username,
            claims.sub
        )
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AuthError::Internal)?;

        if existing.is_some() {
            return Err(AuthError::UsernameTaken);
        }
    }

    let user_row = sqlx::query!(
        r#"
        UPDATE users
        SET 
            firstname = COALESCE($1, firstname),
            lastname = COALESCE($2, lastname),
            username = COALESCE($3, username)
        WHERE id = $4
        RETURNING id, firstname, lastname, email, username, has_profile_picture, created_at
        "#,
        payload.firstname,
        payload.lastname,
        payload.username,
        claims.sub
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to update user profile");
        AuthError::Internal
    })?;

    Ok(Json(UserProfileResponse {
        id: user_row.id,
        firstname: user_row.firstname,
        lastname: user_row.lastname,
        email: user_row.email,
        username: user_row.username,
        has_profile_picture: user_row.has_profile_picture,
        created_at: user_row.created_at,
    }))
}

pub async fn upload_profile_picture(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    mut multipart: Multipart,
) -> Result<Json<()>, AuthError> {
    while let Some(field) = multipart.next_field().await.map_err(|_| AuthError::Internal)? {
        if field.name() == Some("image") {
            let data = field.bytes().await.map_err(|_| AuthError::Internal)?;
            upload_profile_image(&data, &state.s3, &claims.sub).await?;
            
            sqlx::query!(
                "UPDATE users SET has_profile_picture = true WHERE id = $1",
                claims.sub
            )
            .execute(&state.db)
            .await
            .map_err(|_| AuthError::Internal)?;
            
            return Ok(Json(()));
        }
    }

    Err(AuthError::Internal) // No image found
}

pub async fn delete_profile_picture(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<()>, AuthError> {
    delete_profile_image(&state.s3, &claims.sub).await?;
    
    sqlx::query!(
        "UPDATE users SET has_profile_picture = false WHERE id = $1",
        claims.sub
    )
    .execute(&state.db)
    .await
    .map_err(|_| AuthError::Internal)?;
    
    Ok(Json(()))
}
