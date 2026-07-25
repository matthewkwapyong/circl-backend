use crate::error::CommunityError;

use axum::{body::Bytes, extract::{FromRequest, Request}};
use url::Url;
use serde::{Serialize,Deserialize};
use axum::{extract::Multipart};




#[derive(Serialize, Deserialize)]
pub struct Post {
    pub id: String,
    pub community_id: String,
    pub author_id: String,
    pub post_type: String,
    pub title: Option<String>,
    pub body: Option<String>,
    pub link_url: Option<String>,
    pub likes: i32,
    pub comment_count: i32,
    pub is_pinned: bool,
    pub is_locked: bool,
    pub created_at: chrono::NaiveDateTime,
    pub updated_at: chrono::NaiveDateTime,
    pub media: Option<Vec<PostMedia>>,
}
#[derive(Serialize, Deserialize)]
pub struct PostMedia {
    pub id: String,
    pub post_id: String,
    pub url: String,
    pub media_type: String,
    pub position: i32,
}

pub struct CreatePost {
    pub title: Option<String>,
    pub body: Option<String>,
    pub post_type: String,
    pub link_url: Option<String>,
    pub images: Vec<Image>,
}
#[derive(Clone, Debug)]
pub struct Image {
    pub bytes: Bytes,
    pub pos: u8,
}
#[derive(Serialize, Deserialize)]
pub struct Comment {
    pub parent_id: Option<String>,
    pub body: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct UpdateComment {
    pub body: String,
}

#[derive(Debug)]
pub struct UpdatePost {
    pub title: Option<String>,
    pub body: Option<String>,
    pub link_url: Option<String>,
    pub new_images: Vec<Image>,
    pub existing_media: Vec<String>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")] // This is the key! It maps "like" -> LikeAction::Like
pub enum LikeAction {
    Like,
    Unlike,
}

impl<S> FromRequest<S> for UpdatePost
where
    S: Send + Sync,
{
    type Rejection = CommunityError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let mut form = Multipart::from_request(req, state)
            .await
            .map_err(|_| CommunityError::Internal)?;

        let mut post = UpdatePost {
            title: None,
            body: None,
            link_url: None,
            new_images: vec![],
            existing_media: vec![],
        };
        let mut pos = 0;

        while let Some(field) = form
            .next_field()
            .await
            .map_err(|_| CommunityError::Internal)?
        {
            let name = field.name().ok_or(CommunityError::Internal)?.to_string();

            match name.as_str() {
                "title" => {
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;
                    post.title = Some(
                        String::from_utf8(data.to_vec())
                            .map_err(|_| CommunityError::InvalidInput("invalid title".into()))?,
                    );
                }
                "body" => {
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;
                    post.body = Some(
                        String::from_utf8(data.to_vec())
                            .map_err(|_| CommunityError::InvalidInput("invalid body".into()))?,
                    );
                }
                "link_url" => {
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;
                    let url_string = String::from_utf8(data.to_vec())
                        .map_err(|_| CommunityError::InvalidInput("invalid url encoding".into()))?;

                    // Perform the URL validation
                    if !url_string.is_empty() {
                        Url::parse(&url_string).map_err(|_| {
                            CommunityError::InvalidInput(
                                "The provided link_url is not a valid URL".into(),
                            )
                        })?;
                    }

                    post.link_url = Some(url_string);
                }
                "new_images" => {
                    // enforce max 5 images here
                    if post.new_images.len() >= 5 {
                        return Err(CommunityError::InvalidInput("max 5 images allowed".into()));
                    }
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;
                    post.new_images.push(Image {
                        bytes: data,
                        pos: pos,
                    });
                    pos += 1;
                }
                "existing_media" => {
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;

                    let string = String::from_utf8(data.to_vec())
                        .map_err(|_| CommunityError::InvalidInput("invalid url encoding".into()))?;
                    post.existing_media.push(string);
                }
                _ => {}
            }
        }

        Ok(post)
    }
}

impl<S> FromRequest<S> for CreatePost
where
    S: Send + Sync,
{
    type Rejection = CommunityError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let mut form = Multipart::from_request(req, state)
            .await
            .map_err(|_| CommunityError::Internal)?;

        let mut post = CreatePost {
            title: None,
            body: None,
            post_type: String::new(),
            link_url: None,
            images: vec![],
        };
        let mut pos = 0;

        while let Some(field) = form
            .next_field()
            .await
            .map_err(|_| CommunityError::Internal)?
        {
            let name = field.name().ok_or(CommunityError::Internal)?.to_string();

            match name.as_str() {
                "title" => {
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;
                    post.title = Some(
                        String::from_utf8(data.to_vec())
                            .map_err(|_| CommunityError::InvalidInput("invalid title".into()))?,
                    );
                }
                "body" => {
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;
                    post.body = Some(
                        String::from_utf8(data.to_vec())
                            .map_err(|_| CommunityError::InvalidInput("invalid body".into()))?,
                    );
                }
                "type" => {
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;
                    post.post_type = String::from_utf8(data.to_vec())
                        .map_err(|_| CommunityError::InvalidInput("invalid type".into()))?;
                }
                "link_url" => {
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;
                    let url_string = String::from_utf8(data.to_vec())
                        .map_err(|_| CommunityError::InvalidInput("invalid url encoding".into()))?;

                    // Perform the URL validation
                    if !url_string.is_empty() {
                        Url::parse(&url_string).map_err(|_| {
                            CommunityError::InvalidInput(
                                "The provided link_url is not a valid URL".into(),
                            )
                        })?;
                    }

                    post.link_url = Some(url_string);
                }
                "images" => {
                    // enforce max 5 images here
                    if post.images.len() >= 5 {
                        return Err(CommunityError::InvalidInput("max 5 images allowed".into()));
                    }
                    let data = field.bytes().await.map_err(|_| CommunityError::Internal)?;
                    post.images.push(Image {
                        bytes: data,
                        pos: pos,
                    });
                    pos += 1;
                }
                _ => {}
            }
        }

        Ok(post)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AdminPostDto {
    pub id: String,
    pub community_id: String,
    pub community_name: Option<String>,
    pub community_slug: Option<String>,
    pub author_id: String,
    pub title: Option<String>,
    pub body: Option<String>,
    pub likes: i32,
    pub comment_count: i32,
    pub is_pinned: bool,
    pub is_locked: bool,
    pub created_at: chrono::NaiveDateTime,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePostLockedDto {
    pub is_locked: bool,
}
