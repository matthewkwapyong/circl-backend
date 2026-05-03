
use crate::dto::user::InternalUserDtoBatchRequest;
use crate::error::CommunityError;
use crate::posts::dto;
use aws_sdk_s3::Client;
use image::DynamicImage;
use image::imageops::FilterType;
use std::io::Cursor;

pub async fn compress_image(image: &dto::Image) -> Result<DynamicImage, CommunityError> {
	
    let img = image::ImageReader::new(Cursor::new(&image.bytes))
        .with_guessed_format()
        .map_err(|e| {
            tracing::error!(
                error = %e,
            );
            CommunityError::Internal
        })?
        .decode()
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to decode image"
            );
            CommunityError::Internal
        })?;
    Ok(img.resize(720, 640, FilterType::Gaussian))
}

pub async fn delete_file(filename: &str, client: &Client) -> Result<(), CommunityError> {
	
    client
        .delete_object()
        .bucket("circl")
        .key(filename)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to delete failed image from S3"
            );
            CommunityError::Internal
        })?;
    Ok(())
}

pub async fn get_batch_users(
    user_ids: Vec<String>,
    auth_service_url: &str,
    internal_secret: &str,
) -> Result<Vec<crate::dto::user::User>, CommunityError> {
	
    let batch_req = reqwest::Client::new()
        .post(format!("{}/auth/internal/users/batch", auth_service_url,))
        .header("x-internal-secret", internal_secret)
        .json(&InternalUserDtoBatchRequest { users: user_ids })
        .send()
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to fetch users"
            );
            CommunityError::Internal
        })?;
    if batch_req.status() == reqwest::StatusCode::OK {
        let users: Vec<crate::dto::user::User> = batch_req.json().await.map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to parse users response"
            );
            CommunityError::Internal
        })?;
        Ok(users)
    } else {
        Err(CommunityError::Internal)
    }
}

pub async fn verify_subscription(
    user_id: &str,
    community_id: &str,
    client: &reqwest::Client,
    subscription_url: &str,
) -> Result<(), CommunityError> {
    let community = client
        .get(format!(
            "{}/subcription/verify/{}/{}",
            subscription_url, community_id, user_id
        ))
        .send()
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to fetch community"
            );
            CommunityError::Internal
        })?;
    if community.status() == reqwest::StatusCode::OK {
        Ok(())
    } else {
        Err(CommunityError::Internal)
    }
}
