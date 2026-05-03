use crate::dto;
use crate::error::CommunityError;
use sqlx::{self, PgPool};
pub async fn cache_users(
    users: &Vec<dto::user::User>,
    pool: &PgPool,
) -> Result<(), CommunityError> {
    for user in users {
        sqlx::query!(
			"INSERT INTO community.users (id, username) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET username = $2",
			user.id,
			user.username,
			// user.avatar_url,
		).execute(pool).await.map_err(|e| {
			tracing::error!(e=%e, "Failed to cache user");
			CommunityError::Internal
		})?;
    }
    Ok(())
}
pub async fn cache_user(user: &dto::user::User, pool: &PgPool) -> Result<(), CommunityError> {
    sqlx::query!(
		"INSERT INTO community.users (id, username) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET username = $2",
		user.id,
		user.username,
		// user.avatar_url,
	).execute(pool).await.map_err(|e| {
		tracing::error!(e=%e, "Failed to cache user");
		CommunityError::Internal
	})?;
    Ok(())
}

pub async fn fetch_and_cache_user(
    auth_service_url: &str,
    internal_secret: &str,
    user_id: &str,
    pool: &PgPool,
) -> Result<crate::dto::user::User, CommunityError> {
    let res = reqwest::Client::new()
        .get(format!(
            "{}/auth/internal/users/{}",
            auth_service_url, user_id
        ))
        .header("x-internal-secret", internal_secret)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(e=%e);
            CommunityError::Internal
        })?;
    if res.status() != reqwest::StatusCode::OK {
        return Err(CommunityError::Internal);
    }
    let user: crate::dto::user::User = res.json().await.map_err(|_| CommunityError::Internal)?;
    cache_user(&user, pool).await?;
    return Ok(user);
}
