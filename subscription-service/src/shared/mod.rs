pub mod dto;
use serde::{Deserialize, Serialize};

use crate::error::SubscriptionError;
use reqwest::StatusCode;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
    #[serde(default)]
    pub status: Option<String>,
}

impl Claims {
    pub fn is_suspended(&self) -> bool {
        self.status.as_deref() == Some("suspended")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InternalUserDto {
    pub id: String,
    pub username: Option<String>,
    pub email: String,
}

pub async fn get_user_auth_service(
    http: &reqwest::Client,
    auth_service_url: &str,
    internal_secret: &str,
    user_id: &str,
) -> Result<InternalUserDto, SubscriptionError> {
    let res = http
        .get(format!(
            "{}/auth/internal/users/{}",
            auth_service_url, user_id
        ))
        .header("x-internal-secret", internal_secret)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(e=%e);
            SubscriptionError::Internal
        })?;

    match res.status() {
        StatusCode::OK => {
            let user: InternalUserDto = res.json().await.map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed to parse user from response"
                );
                SubscriptionError::Internal
            })?;
            Ok(user)
        }
        StatusCode::NOT_FOUND => Err(SubscriptionError::NotFound),
        _ => Err(SubscriptionError::Internal),
    }
}

pub async fn get_full_user_auth_service(
    http: &reqwest::Client,
    auth_service_url: &str,
    internal_secret: &str,
    user_id: &str,
) -> Result<dto::InternalUserFullDto, SubscriptionError> {
    let res = http
        .get(format!(
            "{}/auth/internal/users/{}/full",
            auth_service_url, user_id
        ))
        .header("x-internal-secret", internal_secret)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(e=%e);
            SubscriptionError::Internal
        })?;

    match res.status() {
        StatusCode::OK => {
            let user: dto::InternalUserFullDto = res.json().await.map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed to parse full user from response"
                );
                SubscriptionError::Internal
            })?;
            Ok(user)
        }
        StatusCode::NOT_FOUND => Err(SubscriptionError::NotFound),
        _ => Err(SubscriptionError::Internal),
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InternalCommunityDto {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub owner_id: String,
}
pub async fn get_community(
    http: &reqwest::Client,
    community_service_url: &str,
    internal_secret: &str,
    community_id: &str,
) -> Result<InternalCommunityDto, SubscriptionError> {
    let res = http
        .get(format!(
            "{}/community/verify/{}",
            community_service_url, community_id
        ))
        .header("x-internal-secret", internal_secret)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(e=%e);
            SubscriptionError::Internal
        })?;
    match res.status() {
        StatusCode::OK => {
            let community: InternalCommunityDto = res.json().await.map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed to parse community from response"
                );
                SubscriptionError::Internal
            })?;
            Ok(community)
        }
        StatusCode::NOT_FOUND => Err(SubscriptionError::NotFound),
        _ => Err(SubscriptionError::Internal),
    }
}
