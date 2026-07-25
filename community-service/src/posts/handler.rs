use crate::community_shared;
use crate::dto::pagination::PaginatedResponse;
use crate::dto::user::User;
use crate::posts::dto::{Comment, LikeAction};
use crate::posts::util::get_batch_users;
use crate::posts::{db, model};
use crate::{
    CommunityError, community,
    community_shared::image::upload_image,
    dto::pagination,
    jwt::Claims,
    posts::{
        dto::{self, CreatePost, PostMedia},
        util::delete_file,
    },
    state::AppState,
};
use axum::http::StatusCode;
use axum::Json;
use axum::extract::Query;
use axum::extract::{Extension, Path, State};
use axum::response::IntoResponse;
use cuid::cuid2;
use std::sync::Arc;

pub async fn create_post(
    State(state): State<Arc<AppState>>,
    Path(community_id): Path<String>,
    Extension(claims): Extension<Claims>,
    post: CreatePost,
) -> Result<Json<dto::Post>, CommunityError> {
    claims.ensure_active()?;
    // let CreatePost { title, body, post_type, link_url, images } = Post;
    let community = community::db::get_community_with_settings(&state.db, &community_id).await?;

    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };

    let r = crate::community_shared::get_member(&state.db, &community_id, &claims.sub).await?;
    if r.is_none() {
        return Err(CommunityError::UserIsNotMember);
    }
    if community.is_paid {
        // let client = reqwest::Client::new();
        let member_access =
            community::db::get_member(&state.db, &community.id, &claims.sub).await?;

        if member_access.is_none() {
            return Err(CommunityError::SubscriptionRequired);
        }
        // util::verify_subscription(&claims.sub, &community.id, &client, &state.config.subscription_service_url).await?;
        // subscription::db::verify_subscription(&state.db, &claims.sub, &community_id).await?;
    }
    if !community.allow_posts {
        return Err(CommunityError::PostNotAllowed);
    }

    if post.post_type == "text" {
        if post.title.is_none() {
            return Err(CommunityError::InvalidInput(
                "title is required for text posts".to_string(),
            ));
        }
        // if post.body.is_none() {
        //     return Err(CommunityError::InvalidInput(
        //         "body is required for text posts".to_string(),
        //     ));
        // }
        if post.link_url.is_some() {
            return Err(CommunityError::InvalidInput(
                "link_url is not allowed for text posts".to_string(),
            ));
        }
        if !post.images.is_empty() {
            return Err(CommunityError::InvalidInput(
                "images are not allowed for text posts".to_string(),
            ));
        }
    } else if post.post_type == "link" {
        if post.link_url.is_none() {
            return Err(CommunityError::InvalidInput(
                "link_url is required for link posts".to_string(),
            ));
        }
        if post.title.is_none() {
            return Err(CommunityError::InvalidInput(
                "title is required for link posts".to_string(),
            ));
        }
        if !post.images.is_empty() {
            return Err(CommunityError::InvalidInput(
                "images are not allowed for link posts".to_string(),
            ));
        }
    } else if post.post_type == "image" {
        if post.link_url.is_some() {
            return Err(CommunityError::InvalidInput(
                "link_url is not allowed for image posts".to_string(),
            ));
        }
        if post.images.is_empty() {
            return Err(CommunityError::InvalidInput(
                "images are required for image posts".to_string(),
            ));
        }
        // for image_bytes in &post.images {
        // 	let g = image::ImageReader::new(Cursor::new(&image_bytes.bytes));
        //  	g.fo
        // }
    }
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed start transaction"
        );
        CommunityError::Internal
    })?;
    let post_id = cuid2();
    let post_insert = sqlx::query!("INSERT INTO community.posts (id,community_id,author_id,post_type,title,body,link_url) VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING *",
        post_id,community_id,claims.sub.clone(),post.post_type,post.title,post.body,post.link_url
    ).fetch_one(&mut *tx).await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed insert post"
        );
        CommunityError::Internal
    })?;
    let mut new_post = dto::Post {
        id: post_insert.id,
        community_id: community_id,
        author_id: claims.sub.clone(),
        title: post_insert.title,
        body: post_insert.body,
        post_type: post_insert.post_type,
        link_url: post_insert.link_url,
        is_locked: false,
        likes: 0,
        comment_count: 0,
        is_pinned: post_insert.is_pinned,
        created_at: post_insert.created_at,
        updated_at: post_insert.updated_at,
        media: None,
    };
    if post.post_type == "image" {
        let client = &state.s3;

        let mut img_urls: Vec<String> = vec![];
        for image in &post.images {
            let img_id = cuid2();
            match upload_image(&image.bytes, client, &img_id).await {
                Ok(url) => img_urls.push(url),
                Err(e) => {
                    for img in &img_urls {
                        delete_file(img, client).await.ok();
                    }
                    tracing::error!(
                        error = %e,
                        "Failed to upload image to S3"
                    );
                    return Err(CommunityError::Internal);
                }
            }
        }

        let mut media: Vec<PostMedia> = vec![];

        for (i, img) in img_urls.iter().enumerate() {
            let post_media = sqlx::query!("INSERT INTO community.post_media (id,post_id,url,media_type,position) VALUES ($1,$2,$3,$4,$5) RETURNING *",
                img, post_id, format!("{}/{}", state.config.r2_public_url ,img), "image", i as i32
            ).fetch_one(&mut *tx).await.map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed insert post image"
                );
                CommunityError::Internal
            })?;
            media.push(PostMedia {
                id: post_media.id,
                post_id: post_media.post_id,
                url: post_media.url,
                media_type: post_media.media_type,
                position: post_media.position,
            });
        }
        new_post.media = Some(media);
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed commit transaction"
        );
        CommunityError::Internal
    })?;
    Ok(Json(new_post))
}

pub async fn update_post(
    State(state): State<Arc<AppState>>,
    Path((community_slug, post_id)): Path<(String, String)>,
    Extension(claims): Extension<Claims>,
    update_post: dto::UpdatePost,
) -> Result<Json<dto::Post>, CommunityError> {
    let community =
        community::db::get_community_with_settings_slug(&state.db, &community_slug).await?;

    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };

    let r = crate::community_shared::get_member(&state.db, &community.id, &claims.sub).await?;
    if r.is_none() {
        return Err(CommunityError::UserIsNotMember);
    }

    let Some(post) = db::internal_get_post(&state.db, &post_id, &community.id).await? else {
        return Err(CommunityError::NotFound);
    };

    if post.author_id != claims.sub {
        return Err(CommunityError::NotPostOwner);
    }

    let mut media_to_delete: Vec<model::PostMedia> = vec![];
    let mut remaining_media: Vec<model::PostMedia> = vec![];
    let current_media = sqlx::query_as!(model::PostMedia,
        	"SELECT id, post_id,media_type, url, position FROM community.post_media WHERE post_id = $1 order by position",
        	post_id
    	)
    	.fetch_all(&state.db)
    	.await
    	.map_err(|e| {
        	tracing::error!(
            	error = %e,
            	"Failed fetch current media"
        	);
        	CommunityError::Internal
    	})?;

    if update_post.existing_media.len() > 0 {
        media_to_delete = current_media
            .clone()
            .into_iter()
            .filter(|m| !update_post.existing_media.contains(&m.id))
            .collect();

        remaining_media = current_media
            .clone()
            .into_iter()
            .filter(|m| update_post.existing_media.contains(&m.id))
            .collect();
        remaining_media.sort_by_key(|p| p.position);
    }

    let mut new_media: Vec<model::PostMedia> = vec![];
    let client = &state.s3;

    if update_post.new_images.len() > 0 {
        let total_media = remaining_media.len() + update_post.new_images.len();
        if total_media > 5 {
            return Err(CommunityError::Internal);
        }
        let mut last = remaining_media.last().map(|m| m.position).unwrap_or(0);
        let mut handles = vec![];
        for image in update_post.new_images {
            let client_clone = client.clone();
            let image_data = image.clone();

            let handle = tokio::spawn(async move {
                let img_id = cuid2();
                upload_image(&image_data.bytes, &client_clone, &img_id).await
            });
            handles.push(handle);
        }
        for handle in handles {
            match handle.await {
                Ok(Ok(url)) => {
                    let k = model::PostMedia {
                        id: cuid2(),
                        post_id: post_id.clone(),
                        media_type: "image".to_string(),
                        url: url,
                        position: (last + 1) as i32,
                    };
                    last += 1;
                    new_media.push(k);
                }
                Ok(Err(e)) => {
                    for img in &new_media {
                        delete_file(&img.url, client).await.ok();
                    }
                    tracing::error!(
                        error = %e,
                        "Failed to upload image to S3"
                    );
                    return Err(CommunityError::Internal);
                }
                _ => {
                    for img in &new_media {
                        delete_file(&img.url, client).await.ok();
                    }
                    tracing::error!("Parallel S3 upload failed");
                    return Err(CommunityError::Internal);
                }
            }
        }
    }

    // let mut img_urls: Vec<String> = vec![];

    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed begin transaction"
        );
        CommunityError::Internal
    })?;

    for i in &media_to_delete {
        sqlx::query!("DELETE FROM community.post_media WHERE id=$1", i.id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed delete post image"
                );
                CommunityError::Internal
            })?;
    }

    let mut media: Vec<dto::PostMedia> = vec![];

    for img in new_media.iter() {
        let post_media = sqlx::query!("INSERT INTO community.post_media (id,post_id,url,media_type,position) VALUES ($1,$2,$3,$4,$5) RETURNING *",
            img.id, img.post_id, format!("{}/{}", state.config.r2_public_url ,img.url), img.media_type, img.position
        ).fetch_one(&mut *tx).await.map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed insert post image"
            );
            CommunityError::Internal
        })?;
        media.push(dto::PostMedia {
            id: post_media.id,
            post_id: post_media.post_id,
            url: post_media.url,
            media_type: post_media.media_type,
            position: post_media.position,
        });
    }
    for (i, img) in remaining_media.iter().enumerate() {
        let post_media = sqlx::query!(
            "UPDATE community.post_media SET position=$2 WHERE id=$1 RETURNING *",
            img.id,
            i as i32
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed update post image"
            );
            CommunityError::Internal
        })?;
        media.push(dto::PostMedia {
            id: post_media.id,
            post_id: post_media.post_id,
            url: post_media.url,
            media_type: post_media.media_type,
            position: post_media.position,
        });
    }

    let post_update = sqlx::query!(
        "UPDATE community.posts SET title=$1, body=$2, link_url=$3, updated_at=NOW() WHERE id=$4 RETURNING *",
        update_post.title,
        update_post.body,
        update_post.link_url,
        post_id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed insert post"
        );
        CommunityError::Internal
    })?;
    let mut new_update = dto::Post {
        id: post_update.id,
        community_id: community.id,
        author_id: claims.sub.clone(),
        title: post_update.title,
        body: post_update.body,
        post_type: post_update.post_type,
        link_url: post_update.link_url,
        is_locked: false,
        likes: post_update.likes,
        comment_count: post_update.comment_count,
        is_pinned: post_update.is_pinned,
        created_at: post_update.created_at,
        updated_at: post_update.updated_at,
        media: None,
    };
    if media.len() == 0 {
        let conv: Vec<dto::PostMedia> = current_media
            .into_iter()
            .map(|post_media| dto::PostMedia {
                id: post_media.id,
                post_id: post_media.post_id,
                url: post_media.url,
                media_type: post_media.media_type,
                position: post_media.position,
            })
            .collect();
        new_update.media = Some(conv)
    } else {
        new_update.media = Some(media);
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed commit transaction"
        );
        CommunityError::Internal
    })?;
    for i in media_to_delete {
        delete_file(&i.url, client).await?;
    }
    Ok(Json(new_update))
}

pub async fn delete_post(
    State(state): State<Arc<AppState>>,
    Path((community_slug, post_id)): Path<(String, String)>,
    Extension(claims): Extension<Claims>,
) -> Result<impl IntoResponse, CommunityError> {
    let community =
        community::db::get_community_with_settings_slug(&state.db, &community_slug).await?;

    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };

    let member = crate::community_shared::get_member(&state.db, &community.id, &claims.sub).await?;

    let Some(member) = member else {
        return Err(CommunityError::UserIsNotMember);
    };

    let Some(post) = db::internal_get_post(&state.db, &post_id, &community.id).await? else {
        return Err(CommunityError::NotFound);
    };
    if member.role == "owner".to_string() || member.role == "moderator".to_string() {
        db::delete_post(&state.db, &post_id, &community.id).await?;
    } else if post.author_id != claims.sub {
        return Err(CommunityError::NotPostOwner);
    }
    db::delete_post(&state.db, &post_id, &community.id).await?;

    Ok(())
}

pub async fn get_posts(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(community_id): Path<String>,
    Query(pagination): Query<pagination::PaginationParams>,
) -> Result<impl IntoResponse, CommunityError> {
    let community = community::db::get_community_with_settings(&state.db, &community_id).await?;
    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };
    if community.is_private {
        let user = community::db::get_member(&state.db, &community_id, &claims.sub).await?;
        if user.is_none() {
            return Err(CommunityError::UserIsNotMember);
        }
    }
    if community.is_paid {
        let member_access =
            community::db::get_member(&state.db, &community.id, &claims.sub).await?;

        if member_access.is_none() {
            return Err(CommunityError::SubscriptionRequired);
        }
    }

    let mut posts: Vec<model::Post> =
        db::get_posts(&state.db, &community_id, pagination, &claims.sub).await?;
    let user_ids: Vec<String> = posts
        .iter()
        .filter(|p| p.author.is_none())
        .map(|p| p.author_id.clone())
        .collect();
    if user_ids.is_empty() {
        let next_cursor = posts.last().map(|m| m.created_at.to_string());

        let res = pagination::PaginatedResponse {
            data: posts,
            next_cursor: next_cursor,
        };
        return Ok(Json(res));
    }
    let users = get_batch_users(
        user_ids,
        &state.config.auth_service_url,
        &state.config.internal_secret,
    )
    .await?;
    crate::community_shared::users::cache_users(&users, &state.db).await?;

    let users_map = users
        .iter()
        .map(|e| (e.id.clone(), e.username.clone()))
        .collect::<std::collections::HashMap<_, _>>();
    for post in posts.iter_mut() {
        if post.author.is_none() {
            if let Some(username) = users_map.get(&post.author_id.clone()) {
                post.author = Some(sqlx::types::Json(User {
                    id: post.author_id.clone(),
                    username: username.clone(),
                    // avatar_url: None,
                }));
            }
        }
    }

    let next_cursor = posts.last().map(|m| m.created_at.to_string());

    let res = pagination::PaginatedResponse {
        data: posts,
        next_cursor: next_cursor,
    };
    Ok(Json(res))
}

pub async fn get_single_post(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path((community_id, post_id)): Path<(String, String)>,
) -> Result<impl IntoResponse, CommunityError> {
    let community =
        community::db::get_community_with_settings_slug(&state.db, &community_id).await?;
    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };
    if community.is_private {
        let user = community::db::get_member(&state.db, &community_id, &claims.sub).await?;
        if user.is_none() {
            return Err(CommunityError::UserIsNotMember);
        }
    }
    if community.is_paid {
        let member_access =
            community::db::get_member(&state.db, &community.id, &claims.sub).await?;

        if member_access.is_none() {
            return Err(CommunityError::SubscriptionRequired);
        }
    }
    let post = db::get_post(&state.db, &community_id, &claims.sub, &post_id).await?;
    let Some(mut post) = post else {
        return Err(CommunityError::NotFound);
    };
    if !post.author.is_none() {
        return Ok(Json(post));
    }
    let res = reqwest::Client::new()
        .get(format!(
            "{}/auth/internal/users/{}",
            &state.config.auth_service_url, post.author_id
        ))
        .header("x-internal-secret", &state.config.internal_secret)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(e=%e);
            CommunityError::Internal
        })?;
    if res.status() == reqwest::StatusCode::OK {
        let user: crate::dto::user::User =
            res.json().await.map_err(|_| CommunityError::Internal)?;
        crate::community_shared::users::cache_user(&user, &state.db).await?;
        post.author = Some(sqlx::types::Json(user));
        return Ok(Json(post));
    } else {
        return Err(CommunityError::Internal);
    }
}

pub async fn like_post(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path((community_slug, post_id, action)): Path<(String, String, LikeAction)>,
) -> Result<(), CommunityError> {
    claims.ensure_active()?;
    let Some(community) =
        community::db::get_community_with_settings_slug(&state.db, &community_slug).await?
    else {
        return Err(CommunityError::NotFound);
    };
    if community.is_private {
        let user = community::db::get_member(&state.db, &community.id, &claims.sub).await?;
        if user.is_none() {
            return Err(CommunityError::UserIsNotMember);
        }
    }
    if community.is_paid {
        let member_access =
            community::db::get_member(&state.db, &community.id, &claims.sub).await?;

        if member_access.is_none() {
            return Err(CommunityError::SubscriptionRequired);
        }
    }
    let Some(post) = db::internal_get_post(&state.db, &post_id, &community.id).await? else {
        return Err(CommunityError::NotFound);
    };
    db::like_post(&state.db, &post_id, &claims.sub, &action).await?;

    if let LikeAction::Like = action {
        let actor = crate::community_shared::users::fetch_and_cache_user(
            &state.config.auth_service_url,
            &state.config.internal_secret,
            &claims.sub,
            &state.db,
        )
        .await?;

        let event = shared::inapp_events::InAppEvent::PostLiked {
            event_id: cuid2(),
            actor_id: claims.sub.clone(),
            actor_username: actor.username,
            post_id: post_id.clone(),
            post_title: post.title.unwrap_or_default(),
            community_slug: community.slug.clone(),
            recipient_id: post.author_id.clone(),
        };

        let _ = state
            .amqp
            .basic_publish(
                "app.events",
                "notification.post_liked",
                lapin::options::BasicPublishOptions::default(),
                serde_json::to_vec(&event).unwrap().as_ref(),
                lapin::BasicProperties::default()
                    .with_content_type("application/json".into())
                    .with_delivery_mode(2),
            )
            .await;
    }

    Ok(())
}

////
/// Comment Handlers
///

#[axum::debug_handler]
pub async fn create_comment(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path((community_id, post_id)): Path<(String, String)>,
    Json(comment): Json<Comment>,
) -> Result<Json<model::Comment>, CommunityError> {
    claims.ensure_active()?;
    let Some(community) =
        community::db::get_community_with_settings_slug(&state.db, &community_id).await?
    else {
        return Err(CommunityError::NotFound);
    };
    if community.is_private {
        let user = community::db::get_member(&state.db, &community_id, &claims.sub).await?;
        if user.is_none() {
            return Err(CommunityError::UserIsNotMember);
        }
    }
    if community.is_paid {
        let member_access =
            community::db::get_member(&state.db, &community.id, &claims.sub).await?;
        if member_access.is_none() {
            return Err(CommunityError::SubscriptionRequired);
        }
        // let client = reqwest::Client::new();
        // util::verify_subscription(&claims.sub, &community.id, &client, &state.config.subscription_service_url).await?;
        // subscription::db::verify_subscription(&state.db, &claims.sub, &community_id).await?;
    }
    if !community.allow_posts {
        return Err(CommunityError::PostNotAllowed);
    }

    let Some(post) = db::internal_get_post(&state.db, &post_id, &community.id).await? else {
        return Err(CommunityError::NotFound);
    };

    let is_reply = comment.parent_id.is_some();
    let parent_comment_id = comment.parent_id.clone();

    let parent_comment = if let Some(ref pid) = parent_comment_id {
        db::get_comment(&state.db, &post_id, pid).await?
    } else {
        None
    };

    let new_comment = db::create_comment(&state.db, &post_id, &claims.sub, comment).await?;

    let actor = crate::community_shared::users::fetch_and_cache_user(
        &state.config.auth_service_url,
        &state.config.internal_secret,
        &claims.sub,
        &state.db,
    )
    .await?;

    let comment_preview = new_comment.body.chars().take(100).collect::<String>();

    if is_reply {
        if let Some(parent) = parent_comment {
            let event = shared::inapp_events::InAppEvent::CommentReplied {
                event_id: cuid2(),
                actor_id: claims.sub.clone(),
                actor_username: actor.username,
                comment_id: new_comment.id.clone(),
                comment_preview,
                parent_comment_id: parent.id.clone(),
                post_id: post_id.clone(),
                community_slug: community.slug.clone(),
                recipient_id: parent.author_id.clone(),
            };
            let _ = state
                .amqp
                .basic_publish(
                    "app.events",
                    "notification.comment_replied",
                    lapin::options::BasicPublishOptions::default(),
                    serde_json::to_vec(&event).unwrap().as_ref(),
                    lapin::BasicProperties::default()
                        .with_content_type("application/json".into())
                        .with_delivery_mode(2),
                )
                .await;
        }
    } else {
        let event = shared::inapp_events::InAppEvent::PostCommented {
            event_id: cuid2(),
            actor_id: claims.sub.clone(),
            actor_username: actor.username,
            post_id: post_id.clone(),
            post_title: post.title.unwrap_or_default(),
            comment_id: new_comment.id.clone(),
            comment_preview,
            community_slug: community.slug.clone(),
            recipient_id: post.author_id.clone(),
        };
        let _ = state
            .amqp
            .basic_publish(
                "app.events",
                "notification.post_commented",
                lapin::options::BasicPublishOptions::default(),
                serde_json::to_vec(&event).unwrap().as_ref(),
                lapin::BasicProperties::default()
                    .with_content_type("application/json".into())
                    .with_delivery_mode(2),
            )
            .await;
    }

    Ok(Json(new_comment))
}

#[axum::debug_handler]
pub async fn get_comments(
    State(state): State<Arc<AppState>>,
    Path((community_id, post_id)): Path<(String, String)>,
    Extension(claims): Extension<Claims>,
    Query(pagination): Query<pagination::PaginationParams>,
) -> Result<Json<PaginatedResponse<model::Comment>>, CommunityError> {
    let Some(community) =
        community::db::get_community_with_settings_slug(&state.db, &community_id).await?
    else {
        return Err(CommunityError::NotFound);
    };
    if community.is_private {
        let user = community::db::get_member(&state.db, &community_id, &claims.sub).await?;
        if user.is_none() {
            return Err(CommunityError::UserIsNotMember);
        }
    }
    if community.is_paid {
        let member_access =
            community::db::get_member(&state.db, &community.id, &claims.sub).await?;

        if member_access.is_none() {
            return Err(CommunityError::SubscriptionRequired);
        }
    }
    let mut comments = db::get_comments(&state.db, &post_id, &claims.sub, pagination).await?;
    let user_ids: Vec<String> = comments
        .iter()
        .filter(|c| c.author.is_none())
        .map(|c| c.author_id.clone())
        .collect();
    if user_ids.is_empty() {
        let next_cursor = comments.last().map(|m| m.created_at.to_string());

        let res = pagination::PaginatedResponse {
            data: comments,
            next_cursor: next_cursor,
        };
        return Ok(Json(res));
    }
    let users = get_batch_users(
        user_ids,
        &state.config.auth_service_url,
        &state.config.internal_secret,
    )
    .await?;
    crate::community_shared::users::cache_users(&users, &state.db).await?;
    let users_map = users
        .iter()
        .map(|e| (e.id.clone(), e.username.clone()))
        .collect::<std::collections::HashMap<_, _>>();
    for comment in comments.iter_mut() {
        if comment.author.is_none() {
            if let Some(username) = users_map.get(&comment.author_id.clone()) {
                comment.author = Some(sqlx::types::Json(User {
                    id: comment.author_id.clone(),
                    username: username.clone(),
                    // avatar_url: None,
                }));
            }
        }
    }

    let next_cursor = comments.last().map(|m| m.created_at.to_string());

    let res = pagination::PaginatedResponse {
        data: comments,
        next_cursor: next_cursor,
    };

    Ok(Json(res))
}

#[axum::debug_handler]
pub async fn get_comment_replies(
    State(state): State<Arc<AppState>>,
    Path((community_id, post_id, parent_id)): Path<(String, String, String)>,
    Extension(claims): Extension<Claims>,
    Query(pagination): Query<pagination::PaginationParams>,
) -> Result<Json<PaginatedResponse<model::Comment>>, CommunityError> {
    let Some(community) =
        community::db::get_community_with_settings_slug(&state.db, &community_id).await?
    else {
        return Err(CommunityError::NotFound);
    };
    if community.is_private {
        let user = community::db::get_member(&state.db, &community_id, &claims.sub).await?;
        if user.is_none() {
            return Err(CommunityError::UserIsNotMember);
        }
    }
    if community.is_paid {
        let member_access =
            community::db::get_member(&state.db, &community.id, &claims.sub).await?;

        if member_access.is_none() {
            return Err(CommunityError::SubscriptionRequired);
        }
    }

    let mut comments: Vec<model::Comment> = db::get_reply_comments(
        &state.db,
        &post_id,
        &parent_id,
        &claims.sub.clone(),
        pagination,
    )
    .await?;

    let user_ids: Vec<String> = comments
        .iter()
        .filter(|c| c.author.is_none())
        .map(|c| c.author_id.clone())
        .collect();
    if user_ids.is_empty() {
        let next_cursor = comments.last().map(|m| m.created_at.to_string());

        let res = pagination::PaginatedResponse {
            data: comments,
            next_cursor: next_cursor,
        };
        return Ok(Json(res));
    }
    let users = get_batch_users(
        user_ids,
        &state.config.auth_service_url,
        &state.config.internal_secret,
    )
    .await?;
    crate::community_shared::users::cache_users(&users, &state.db).await?;
    let users_map = users
        .iter()
        .map(|e| (e.id.clone(), e.username.clone()))
        .collect::<std::collections::HashMap<_, _>>();
    for comment in comments.iter_mut() {
        if comment.author.is_none() {
            if let Some(username) = users_map.get(&comment.author_id) {
                comment.author = Some(sqlx::types::Json(User {
                    id: comment.author_id.clone(),
                    username: username.clone(),
                    // avatar_url: None,
                }));
            }
        }
    }

    let next_cursor = comments.last().map(|m| m.created_at.to_string());

    let res = pagination::PaginatedResponse {
        data: comments,
        next_cursor: next_cursor,
    };

    Ok(Json(res))
}
pub async fn like_comment(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path((community_slug, post_id, comment_id, action)): Path<(String, String, String, LikeAction)>,
) -> Result<(), CommunityError> {
    claims.ensure_active()?;
    let Some(community) =
        community::db::get_community_with_settings_slug(&state.db, &community_slug).await?
    else {
        return Err(CommunityError::NotFound);
    };
    if community.is_private {
        let user = community::db::get_member(&state.db, &community.id, &claims.sub).await?;
        if user.is_none() {
            return Err(CommunityError::UserIsNotMember);
        }
    }
    if community.is_paid {
        let member_access =
            community::db::get_member(&state.db, &community.id, &claims.sub).await?;

        if member_access.is_none() {
            return Err(CommunityError::SubscriptionRequired);
        }
    }
    let Some(comment) = db::get_comment(&state.db, &post_id, &comment_id).await? else {
        return Err(CommunityError::NotFound);
    };
    db::like_comment(&state.db, &comment_id, &claims.sub, &action).await?;

    if action == LikeAction::Like {
        let actor = crate::community_shared::users::fetch_and_cache_user(
            &state.config.auth_service_url,
            &state.config.internal_secret,
            &claims.sub,
            &state.db,
        )
        .await?;

        let comment_preview = comment.body.chars().take(100).collect::<String>();
        let event = shared::inapp_events::InAppEvent::CommentLiked {
            event_id: cuid2(),
            actor_id: claims.sub.clone(),
            actor_username: actor.username,
            comment_id: comment_id.clone(),
            comment_preview,
            post_id: post_id.clone(),
            community_slug: community.slug.clone(),
            recipient_id: comment.author_id.clone(),
        };

        let _ = state
            .amqp
            .basic_publish(
                "app.events",
                "notification.comment_liked",
                lapin::options::BasicPublishOptions::default(),
                serde_json::to_vec(&event).unwrap().as_ref(),
                lapin::BasicProperties::default()
                    .with_content_type("application/json".into())
                    .with_delivery_mode(2),
            )
            .await;
    }

    Ok(())
}

pub async fn update_comment(
    State(state): State<Arc<AppState>>,
    Path((community_slug, post_id, comment_id)): Path<(String, String, String)>,
    Extension(claims): Extension<Claims>,
    Json(comment): Json<dto::UpdateComment>,
) -> Result<Json<dto::UpdateComment>, CommunityError> {
    let Some(community) =
        community::db::get_community_with_settings_slug(&state.db, &community_slug).await?
    else {
        return Err(CommunityError::NotFound);
    };
    let user = community::db::get_member(&state.db, &community.id, &claims.sub).await?;

    let Some(user) = user else {
        return Err(CommunityError::Unauthorized);
    };
    let comment_db = db::get_comment(&state.db, &post_id, &comment_id).await?;
    if let Some(comment_db) = comment_db {
        if user.role == String::from("owner") || user.role == String::from("moderator") {
            db::update_comment(&state.db, &post_id, &comment_id, &comment.body).await?;
        } else if comment_db.author_id != claims.sub {
            return Err(CommunityError::Unauthorized);
        }
        db::update_comment(&state.db, &post_id, &comment_id, &comment.body).await?;
    } else {
        return Err(CommunityError::CommentNotFound);
    }

    Ok(Json(comment))
}

pub async fn delete_comment(
    State(state): State<Arc<AppState>>,
    Path((community_slug, post_id, comment_id)): Path<(String, String, String)>,
    Extension(claims): Extension<Claims>,
) -> Result<(), CommunityError> {
    let Some(community) =
        community::db::get_community_with_settings_slug(&state.db, &community_slug).await?
    else {
        return Err(CommunityError::NotFound);
    };
    let user = community::db::get_member(&state.db, &community.id, &claims.sub).await?;

    let Some(user) = user else {
        return Err(CommunityError::Unauthorized);
    };

    let comment = db::get_comment(&state.db, &post_id, &comment_id).await?;

    if let Some(comment) = comment {
        if user.role == String::from("owner") || user.role == String::from("moderator") {
            db::delete_comment(&state.db, &post_id, &comment_id).await?;
        } else if comment.author_id != claims.sub {
            return Err(CommunityError::Unauthorized);
        }
        db::delete_comment(&state.db, &post_id, &comment_id).await?;
    } else {
        return Err(CommunityError::CommentNotFound);
    }
    Ok(())
}

#[derive(serde::Deserialize)]
pub struct FeedQueryParams {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
    pub sort: Option<String>,
}

pub async fn get_feed_posts(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Query(params): Query<FeedQueryParams>,
) -> Result<impl IntoResponse, CommunityError> {
    let sort = params.sort.clone().unwrap_or_else(|| "new".to_string());
    let pagination = pagination::PaginationParams {
        cursor: params.cursor.clone(),
        limit: params.limit,
        direction: None,
    };

    let mut posts = db::get_feed_posts(&state.db, &claims.sub, &sort, pagination).await?;

    let user_ids: Vec<String> = posts
        .iter()
        .filter(|p| p.author.is_none())
        .map(|p| p.author_id.clone())
        .collect();

    if user_ids.is_empty() {
        let next_cursor = if sort == "top" {
            posts.last().map(|m| format!("{}_{}", m.likes, m.created_at.to_string()))
        } else {
            posts.last().map(|m| m.created_at.to_string())
        };

        let res = pagination::PaginatedResponse {
            data: posts,
            next_cursor,
        };
        return Ok(Json(res));
    }

    let users = get_batch_users(
        user_ids,
        &state.config.auth_service_url,
        &state.config.internal_secret,
    )
    .await?;

    crate::community_shared::users::cache_users(&users, &state.db).await?;

    let users_map = users
        .iter()
        .map(|e| (e.id.clone(), e.username.clone()))
        .collect::<std::collections::HashMap<_, _>>();

    for post in posts.iter_mut() {
        if post.author.is_none() {
            if let Some(username) = users_map.get(&post.author_id) {
                post.author = Some(sqlx::types::Json(User {
                    id: post.author_id.clone(),
                    username: username.clone(),
                }));
            }
        }
    }

    let next_cursor = if sort == "top" {
        posts.last().map(|m| format!("{}_{}", m.likes, m.created_at.to_string()))
    } else {
        posts.last().map(|m| m.created_at.to_string())
    };

    let res = pagination::PaginatedResponse {
        data: posts,
        next_cursor,
    };
    Ok(Json(res))
}

#[derive(serde::Deserialize)]
pub struct AdminPostsQuery {
    pub search: Option<String>,
    pub community_id: Option<String>,
}

pub async fn get_admin_posts(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
    Query(query): Query<AdminPostsQuery>,
) -> Result<impl IntoResponse, CommunityError> {
    let posts = db::get_admin_posts(&state.db, query.search.as_deref(), query.community_id.as_deref()).await?;
    Ok(Json(posts))
}

pub async fn update_post_locked(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
    Path(post_id): Path<String>,
    Json(payload): Json<dto::UpdatePostLockedDto>,
) -> Result<impl IntoResponse, CommunityError> {
    let updated = db::update_post_locked(&state.db, &post_id, payload.is_locked).await?;
    if updated {
        Ok(StatusCode::OK)
    } else {
        Err(CommunityError::NotFound)
    }
}

pub async fn delete_post_admin(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
    Path(post_id): Path<String>,
) -> Result<impl IntoResponse, CommunityError> {
    let deleted = db::delete_post_admin(&state.db, &post_id).await?;
    if deleted {
        Ok(StatusCode::OK)
    } else {
        Err(CommunityError::NotFound)
    }
}

