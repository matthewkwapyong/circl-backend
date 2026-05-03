use std::io::Cursor;

use aws_sdk_s3::client::Client;
use aws_sdk_s3::primitives::ByteStream;
use axum::body::Bytes;
use image::DynamicImage;
use image;
use image::imageops::FilterType;


use crate::error::CommunityError;



pub async fn compress_image(image: &Bytes) -> Result<DynamicImage, CommunityError> {
    let img = image::ImageReader::new(Cursor::new(&image))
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
pub async fn upload_image(image: &Bytes, client: &Client, image_id: &str) -> Result<String, CommunityError> {
    let img = compress_image(image).await?;
    let mut bytes: Vec<u8> = vec![];
    img.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::WebP)
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed write to buffer"
            );
            CommunityError::Internal
        })?;
    // let filename = cuid2();
    client
        .put_object()
        .bucket("circl")
        .key(image_id)
        .content_type("image/webp")
        .body(ByteStream::from(bytes))
        .send()
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to upload image to S3"
            );
            CommunityError::Internal
        })?;
    Ok(image_id.to_string())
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
