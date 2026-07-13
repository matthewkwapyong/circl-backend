use crate::error::AuthError;
use aws_sdk_s3::{Client, primitives::ByteStream};
use bytes::Bytes;
use image::DynamicImage;
use std::io::Cursor;

pub async fn compress_image(bytes: &Bytes) -> Result<DynamicImage, AuthError> {
    let img = image::load_from_memory(bytes).map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to load image from memory"
        );
        AuthError::Internal
    })?;

    Ok(img)
}

pub async fn upload_profile_image(
    image: &Bytes,
    client: &Client,
    user_id: &str,
) -> Result<String, AuthError> {
    let img = compress_image(image).await?;
    let mut bytes: Vec<u8> = vec![];
    img.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::WebP)
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed write to buffer"
            );
            AuthError::Internal
        })?;

    let object_key = format!("profiles/{}", user_id);

    client
        .put_object()
        .bucket("circl")
        .key(&object_key)
        .content_type("image/webp")
        .body(ByteStream::from(bytes))
        .send()
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to upload profile image to S3"
            );
            AuthError::Internal
        })?;

    Ok(object_key)
}

pub async fn delete_profile_image(client: &Client, user_id: &str) -> Result<(), AuthError> {
    let object_key = format!("profiles/{}", user_id);

    client
        .delete_object()
        .bucket("circl")
        .key(&object_key)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to delete profile image from S3"
            );
            AuthError::Internal
        })?;

    Ok(())
}
