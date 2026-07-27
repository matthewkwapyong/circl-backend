use axum::{body::Bytes, extract::Multipart};
use axum::{
    extract::{FromRequest, Request},
    http::StatusCode,
};
use chrono::NaiveDateTime;
use serde::{Serialize,Deserialize};
use crate::community::model;

#[derive(Serialize, Deserialize, Debug)]
pub struct UpdateMemberRole{
    pub member_user_id: String,
    pub role: String,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct RemoveMember {
    pub member_user_id: String,
    pub role: String,
}

#[derive(Serialize)]
pub struct Response<'a> {
    pub status: &'a str,
    pub message: &'a str,
}

#[derive(Debug)]
pub struct CreateCommunity {
    pub name: String,
    pub slug: String,
    pub description: String,
    pub is_private: bool,
    pub is_paid: bool,
    pub subscription_option: Option<CommunitySubscriptionOption>,
    pub allow_posts: bool,
    pub allow_comments: bool,
    pub require_approval: bool,
    pub avatar: Option<Bytes>,
    pub banner: Option<Bytes>,
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CommunitySubscriptionOption {
    pub price: bigdecimal::BigDecimal,
    pub currency: String,
    pub interval: String,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Serialize)]
pub struct SubscriptionCreatePlanDto {
    pub owner_id: String,
    pub community_id: String,
    pub name: String,
    pub description: String,
    pub price: bigdecimal::BigDecimal,
    pub interval: String,
    pub currency: String,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Serialize)]
pub struct UserJoinedCommunity {
    pub community_id: String,
    pub community_name: String,
    pub community_slug: String,
    pub community_avatar_url: Option<String>,
    pub role: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct User {
    id: String,
    email: String,
    username: String,
}
#[derive(Serialize, Debug)]
pub struct Community {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub member_count: i32,
    pub is_private: bool,
    pub is_paid: bool,
    pub is_member: bool,
    pub pending_approval: bool,
    pub role: Option<String>,
    // pub subscription_option: Option<CommunitySubscriptionOption>,
    pub settings: Option<CommunitySettings>,
    pub created_at: chrono::NaiveDateTime,
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CommunitySettings {
    pub allow_posts: bool,
    pub allow_comments: bool,
    pub require_approval: bool,
}

pub struct UpdateCommunity {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub avatar: Option<Bytes>,
    pub banner: Option<Bytes>,
    // pub settings: Option<CommunitySettings>,
    //settings
    pub is_private: Option<bool>,
    pub is_paid: Option<bool>,
    pub allow_posts: Option<bool>,
    pub allow_comments: Option<bool>,
    pub require_approval: Option<bool>,
    pub tags: Option<Vec<String>>,
}
impl<S> FromRequest<S> for UpdateCommunity
where
    S: Send + Sync,
{
    type Rejection = axum::http::StatusCode;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let mut form = Multipart::from_request(req, state)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let mut community = UpdateCommunity {
            name: None,
            slug: None,
            description: None,
            avatar: None,
            banner: None,
            is_private: None,
            is_paid: None,
            allow_posts: None,
            allow_comments: None,
            require_approval: None,
            tags: None,
        };

        while let Some(field) = form.next_field().await.unwrap() {
            let name = field.name().unwrap().to_string();
            let data = field.bytes().await.unwrap();
            match name.as_str() {
                "name" => community.name = Some(String::from_utf8(data.to_vec()).unwrap()),
                "description" => {
                    community.description = Some(String::from_utf8(data.to_vec()).unwrap())
                }
                "avatar" => community.avatar = Some(data),
                "banner" => community.banner = Some(data),
                "is_private" => community.is_private = Some(data == Bytes::from("true")),
                "is_paid" => community.is_paid = Some(data == Bytes::from("true")),
                "allow_posts" => community.allow_posts = Some(data == Bytes::from("true")),
                "allow_comments" => community.allow_comments = Some(data == Bytes::from("true")),
                "require_approval" => {
                    community.require_approval = Some(data == Bytes::from("true"))
                }
                "tags" => {
                    let tags_str = String::from_utf8(data.to_vec()).unwrap();
                    let parsed_tags = tags_str.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<String>>();
                    community.tags = Some(parsed_tags);
                }
                _ => {}
            }
        }
        Ok(community)
    }
}

impl<S> FromRequest<S> for CreateCommunity
where
    S: Send + Sync,
{
    type Rejection = axum::http::StatusCode;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let mut form = Multipart::from_request(req, state)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let mut community = CreateCommunity {
            name: String::new(),
            slug: String::new(),
            description: String::new(),
            is_private: false,
            is_paid: false,
            subscription_option: None,
            allow_posts: true,
            allow_comments: true,
            require_approval: false,
            avatar: None,
            banner: None,
            tags: Vec::new(),
        };

        while let Some(field) = form.next_field().await.unwrap() {
            let name = field.name().unwrap().to_string();
            let data = field.bytes().await.unwrap();
            match name.as_str() {
                "name" => community.name = String::from_utf8(data.to_vec()).unwrap(),
                "slug" => community.slug = String::from_utf8(data.to_vec()).unwrap(),
                "description" => community.description = String::from_utf8(data.to_vec()).unwrap(),
                "is_private" => community.is_private = data == Bytes::from("true"),
                "is_paid" => community.is_paid = data == Bytes::from("true"),
                "price" => {
                    community.subscription_option = {
                        Some(CommunitySubscriptionOption {
                            price: String::from_utf8(data.to_vec())
                                .unwrap()
                                .parse::<bigdecimal::BigDecimal>()
                                .unwrap(),
                            currency: String::new(),
                            interval: String::new(),
                            created_at: chrono::Utc::now().naive_utc(),
                        })
                    }
                }
                "currency" => {
                    community.subscription_option = {
                        if let Some(mut val) = community.subscription_option {
                            val.currency = String::from_utf8(data.to_vec()).unwrap();
                            Some(val)
                        } else {
                            None
                        }
                    }
                }
                "billing_interval" => {
                    community.subscription_option = {
                        if let Some(mut val) = community.subscription_option {
                            val.interval = String::from_utf8(data.to_vec()).unwrap();
                            Some(val)
                        } else {
                            None
                        }
                    }
                }
                "allow_posts" => community.allow_posts = data == Bytes::from("true"),
                "allow_comments" => community.allow_comments = data == Bytes::from("true"),
                "require_approval" => community.require_approval = data == Bytes::from("true"),
                "avatar" => community.avatar = Some(data),
                "banner" => community.banner = Some(data),
                "tags" => {
                    let tags_str = String::from_utf8(data.to_vec()).unwrap();
                    let parsed_tags = tags_str.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<String>>();
                    community.tags = parsed_tags;
                }
                _ => {}
            }
        }
        Ok(community)
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TrendingCommunityDto {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub member_count: i32,
    pub is_private: bool,
    pub is_paid: bool,
    pub require_approval: bool,
    pub score: i32,
    pub rank: i32,
    pub created_at: chrono::NaiveDateTime,
    pub tags: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ExplorePostDto {
    pub id: String,
    pub community_id: String,
    pub community_name: String,
    pub community_slug: String,
    pub community_avatar_url: Option<String>,
    pub author_id: String,
    pub author_username: Option<String>,
    pub author_avatar_url: Option<String>,
    pub post_type: String,
    pub title: Option<String>,
    pub body: Option<String>,
    pub link_url: Option<String>,
    pub likes: i32,
    pub comment_count: i32,
    pub created_at: chrono::NaiveDateTime,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TagSectionDto {
    pub tag: String,
    pub communities: Vec<crate::community::model::Community>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ExploreResponseDto {
    pub trending: Vec<TrendingCommunityDto>,
    pub tag_sections: Vec<TagSectionDto>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AdminCommunityMetricsDto {
    pub total_communities: i64,
    pub total_posts: i64,
    pub public_communities: i64,
    pub private_communities: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AdminCommunityDto {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub is_private: bool,
    pub is_paid: bool,
    pub member_count: i32,
    pub created_at: chrono::NaiveDateTime,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCommunityPrivacyDto {
    pub is_private: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CommunitySearchItemDto {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub avatar_url: Option<String>,
    pub member_count: i32,
    pub is_private: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PostSearchItemDto {
    pub id: String,
    pub community_id: String,
    pub community_name: Option<String>,
    pub community_slug: Option<String>,
    pub author_id: String,
    pub title: Option<String>,
    pub body: Option<String>,
    pub likes: i32,
    pub comment_count: i32,
    pub created_at: chrono::NaiveDateTime,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GlobalSearchResultDto {
    pub communities: Vec<CommunitySearchItemDto>,
    pub posts: Vec<PostSearchItemDto>,
}
