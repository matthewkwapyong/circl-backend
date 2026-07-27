use crate::community::dto::{self, CreateCommunity, UpdateCommunity};
use crate::community::{db, model};
use crate::dto::pagination;
use crate::error::CommunityError;
use crate::jwt::Claims;
use crate::state::AppState;
use crate::{community_shared, verify_user_exists};
use axum::extract::{self, Extension, Json, Path, Query, State};
use axum::response::IntoResponse;
use cuid::cuid2;
use reqwest::{self, StatusCode};
use shared::events::AppEvent;
use shared::inapp_events::InAppEvent;
use std::sync::Arc;

struct HeaderExtractor<'a>(&'a axum::http::HeaderMap);
impl<'a> opentelemetry::propagation::Extractor for HeaderExtractor<'a> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|v| v.to_str().ok())
    }
    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(|k| k.as_str()).collect()
    }
}

const PREDEFINED_TAGS: &[&str] = &[
    "Financing",
    "Lifestyle",
    "Community",
    "Wellness",
    "Travel",
    "Creativity",
    "Growth",
    "Technology",
    "Education",
    "Gaming",
    "Sports",
    "Entertainment",
    "Food",
    "Business",
];

fn validate_and_normalize_tags(tags: &[String]) -> Result<Vec<String>, CommunityError> {
    let mut normalized = Vec::new();
    for tag in tags {
        let tag_trimmed = tag.trim();
        if tag_trimmed.is_empty() {
            continue;
        }
        let found = PREDEFINED_TAGS
            .iter()
            .find(|&&allowed| allowed.eq_ignore_ascii_case(tag_trimmed));
        match found {
            Some(&allowed) => {
                if !normalized.contains(&allowed.to_string()) {
                    normalized.push(allowed.to_string());
                }
            }
            None => {
                return Err(CommunityError::InvalidInput(format!(
                    "Invalid tag: {}",
                    tag_trimmed
                )));
            }
        }
    }
    Ok(normalized)
}

#[tracing::instrument(skip(state, claims, headers, form))]
pub async fn create_commmunity(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    headers: axum::http::HeaderMap,
    form: CreateCommunity,
    // Json(body): Json<CreateCommunity>,
) -> Result<impl IntoResponse, CommunityError> {
    use tracing_opentelemetry::OpenTelemetrySpanExt;
    let parent_cx = opentelemetry::global::get_text_map_propagator(|propagator| {
        propagator.extract(&HeaderExtractor(&headers))
    });
    tracing::Span::current().set_parent(parent_cx);

    claims.ensure_active()?;

    let client = reqwest::Client::new();

    let user = verify_user_exists(
        &client,
        &state.config.auth_service_url,
        &state.config.internal_secret,
        &claims.sub,
    )
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed verify use existance"
        );
        CommunityError::Internal
    })?;

    let mut form = form;
    form.tags = validate_and_normalize_tags(&form.tags)?;

    let slug = crate::generate_slug(&form.slug);
    let exist = db::verify_community_exists_slug(&state.db, &slug).await?;

    if exist {
        return Err(CommunityError::CommunityAlreadyExists);
    }
    let community_id = cuid2();

    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed start transaction"
        );
        CommunityError::Internal
    })?;
    let avatar_url = if let Some(avatar) = &form.avatar {
        let id = community_shared::image::upload_image(
            &avatar,
            &state.s3,
            &format!("{}-avatar", community_id),
        )
        .await?;
        Some(format!("{}/{}", state.config.r2_public_url, id))
    } else {
        None
    };
    let banner_url = if let Some(banner) = &form.banner {
        let id = community_shared::image::upload_image(
            &banner,
            &state.s3,
            &format!("{}-banner", community_id),
        )
        .await?;
        Some(format!("{}/{}", state.config.r2_public_url, id))
    } else {
        None
    };

    // let avatar_url = format!("{}/{}", state.config.r2_public_url, avatar);
    // let banner_url = format!("{}/{}", state.config.r2_public_url, banner);

    db::create_community(&mut tx, &community_id, &user, &form, avatar_url, banner_url).await?;

    db::create_default_community_settings(&mut tx, &community_id, &form).await?;
    db::add_member(&mut tx, &community_id, &user.id, "owner", "accepted").await?;

    if form.is_paid {
        let Some(subscription_option) = form.subscription_option else {
            return Err(CommunityError::InvalidInput("".to_string()));
        };
        let plan = dto::SubscriptionCreatePlanDto {
            owner_id: user.id.clone(),
            community_id: community_id.clone(),
            name: form.name.clone(),
            description: String::new(),
            price: subscription_option.price,
            interval: subscription_option.interval.clone(),
            currency: subscription_option.currency.clone(),
            created_at: chrono::Utc::now().naive_utc(),
        };
        let client = reqwest::Client::new();
        let a = client
            .post(&format!(
                "{}/plan/internal/create",
                state.config.subscription_service_url
            ))
            .header("x-internal-secret", &state.config.internal_secret)
            .json(&plan)
            .send()
            .await
            .map_err(|err| {
                tracing::error!(
                    error = %err,
                    "Failed to create subscription plan"
                );
                CommunityError::Internal
            })?;
        if a.status() != reqwest::StatusCode::OK {
            tracing::error!(
                "Failed to create subscription plan: status code {}",
                a.status()
            );
            return Err(CommunityError::Internal);
        }
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;
    let event = AppEvent::CommunityCreated {
        event_id: cuid2(),
        community_id: community_id.clone(),
        owner_id: user.id,
        is_paid: form.is_paid,
    };
    state
        .amqp
        .basic_publish(
            "app.events",        // exchange
            "community.created", // routing key
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&event)
                .map_err(|_| CommunityError::Internal)?
                .as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2), // persistent
        )
        .await
        .map_err(|err| {
            tracing::error!(
                error = %err,
                "Failed to publish community created event"
            );
            CommunityError::Internal
        })?;

    let res = serde_json::json!({
        "created":true,
         "name":slug
    });
    Ok(Json(res))
}

pub async fn get_community(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, CommunityError> {
    let community = db::get_community_with_settings_slug(&state.db, &id).await?;

    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };
    if community.is_private {
        let user = db::get_member(&state.db, &community.id, &claims.sub).await?;
        if user.is_none() {
            return Err(CommunityError::UserIsNotMember);
        }
    }
    if community.is_paid {
        let member_access = db::get_member(&state.db, &community.id, &claims.sub).await?;
        // let member_access =
        //     db::verify_member_paid_access(&state.db, &community.id, &claims.sub).await?;
        if member_access.is_none() {
            let mut community_dto = dto::Community {
                id: community.id,
                name: community.name,
                slug: community.slug,
                description: community.description,
                avatar_url: community.avatar_url,
                banner_url: community.banner_url,
                is_private: community.is_private,
                is_paid: community.is_paid,
                member_count: 0,
                created_at: community.created_at,
                is_member: false,
                pending_approval: false,
                role: None,
                settings: None,
                tags: Vec::new(),
            };
            let tags = db::get_community_tags(&state.db, &community_dto.id).await?;
            community_dto.tags = tags;
            return Ok((StatusCode::OK, Json(community_dto)));
            // return Err(CommunityError::SubscriptionRequired);
        }
    }
    let mut community_dto = dto::Community {
        id: community.id,
        name: community.name,
        slug: community.slug,
        description: community.description,
        avatar_url: community.avatar_url,
        banner_url: community.banner_url,
        is_private: community.is_private,
        is_paid: community.is_paid,
        member_count: community.member_count,
        created_at: community.created_at,
        is_member: false,
        pending_approval: false,
        role: None,
        settings: None,
        tags: Vec::new(),
    };
    let tags = db::get_community_tags(&state.db, &community_dto.id).await?;
    community_dto.tags = tags;
    let member = db::get_member(&state.db, &community_dto.id, &claims.sub.clone()).await?;

    if let Some(member) = member {
        community_dto.is_member = member.state == "accepted";
        community_dto.pending_approval = member.state != "accepted";
        community_dto.role = Some(member.role);
    } else {
        if community.is_private {
            return Ok((StatusCode::FORBIDDEN, Json(community_dto)));
        }
    };

    let community_setting = dto::CommunitySettings {
        allow_posts: community.allow_posts,
        allow_comments: community.allow_comments,
        require_approval: community.require_approval,
    };

    community_dto.settings = Some(community_setting);
    Ok((StatusCode::OK, Json(community_dto)))
}

pub async fn update_community(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
    body: UpdateCommunity,
) -> Result<impl IntoResponse, CommunityError> {
    claims.ensure_active()?;
    let community = db::get_community_with_settings(&state.db, &id).await?;
    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };
    let member = db::get_member(&state.db, &community.id, &claims.sub.clone()).await?;

    let Some(member) = member else {
        return Err(CommunityError::Forbidden);
    };
    if member.role != "owner" {
        return Ok(StatusCode::FORBIDDEN);
    }
    let validated_tags = if let Some(tags) = &body.tags {
        Some(validate_and_normalize_tags(tags)?)
    } else {
        None
    };
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed start transaction"
        );
        CommunityError::Internal
    })?;
    let slug = {
        if let Some(slug) = body.slug {
            Some(crate::generate_slug(&slug))
        } else {
            None
        }
    };

    let avatar_url = if let Some(avatar) = body.avatar {
        let avatar = community_shared::image::upload_image(
            &avatar,
            &state.s3,
            &format!("{}-avatar", community.id),
        )
        .await?;
        let avatar_url = format!("{}/{}", state.config.r2_public_url, avatar);
        Some(avatar_url)
    } else {
        None
    };
    let banner_url = if let Some(banner) = body.banner {
        let banner = community_shared::image::upload_image(
            &banner,
            &state.s3,
            &format!("{}-banner", community.id),
        )
        .await?;
        let banner_url = format!("{}/{}", state.config.r2_public_url, banner);
        Some(banner_url)
    } else {
        None
    };

    sqlx::query!(
        r#"
    UPDATE community.communities
    SET
        name = COALESCE($1, name),
        slug = COALESCE($2, slug),
        description = COALESCE($3, description),
        avatar_url = COALESCE($4, avatar_url),
        banner_url = COALESCE($5, banner_url),
        is_private = COALESCE($6, is_private),
        is_paid = COALESCE($7, is_paid)
    WHERE id = $8
      AND owner_id = $9
      AND is_deleted = false;
    "#,
        body.name,
        slug,
        body.description,
        avatar_url,
        banner_url,
        body.is_private,
        body.is_paid,
        id,
        claims.sub.clone()
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to update community"
        );
        CommunityError::Internal
    })?;

    sqlx::query!(
        r#"
        UPDATE community.community_settings
        SET
            allow_posts = COALESCE($1, allow_posts),
            allow_comments = COALESCE($2, allow_comments)
        WHERE community_id = $3
    "#,
        body.allow_posts,
        body.allow_comments,
        id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to fetch member"
        );
        CommunityError::Internal
    })?;

    if let Some(tags) = validated_tags {
        sqlx::query!(
            "DELETE FROM community.community_tags WHERE community_id = $1",
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to delete existing community tags");
            CommunityError::Internal
        })?;

        for tag in tags {
            sqlx::query!(
                "INSERT INTO community.community_tags (community_id, tag_name) VALUES ($1, $2)",
                id,
                tag
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to insert community tag");
                CommunityError::Internal
            })?;
        }
    }

    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_community(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, CommunityError> {
    claims.ensure_active()?;
    let community = db::get_community_with_settings(&state.db, &id).await?;

    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };
    let member = db::get_member(&state.db, &community.id, &claims.sub.clone()).await?;

    let Some(member) = member else {
        return Err(CommunityError::Forbidden);
    };
    if member.role != "owner" {
        return Ok(StatusCode::FORBIDDEN);
    }
    //TODO DELETE CHANNELS POSTS COMMENTS VOTES SUBSCRIPTIONS AND SUB PLANS
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed start transaction"
        );
        CommunityError::Internal
    })?;

    // sqlx::query!("DELETE FROM community.communities where id = $1", id)
    //     .execute(&mut *tx)
    //     .await
    //     .map_err(|e| {
    //         tracing::error!(
    //             error = %e,
    //             "Failed to delete community"
    //         );
    //         CommunityError::Internal
    //     })?;
    sqlx::query!(
        "UPDATE community.communities SET is_deleted = TRUE, deleted_at = now() WHERE id = $1",
        id
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to delete community"
        );
        CommunityError::Internal
    })?;
    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;

    //TODO publis community.deleted to rabbitmq
    let event = AppEvent::CommunityDeletionRequested {
        event_id: cuid2(),
        community_id: id,
        owner_id: community.owner_id,
        deleted_at: chrono::Utc::now().to_string(),
    };
    state
        .amqp
        .basic_publish(
            "app.events",        // exchange
            "community.deleted", // routing key
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&event)
                .map_err(|_| CommunityError::Internal)?
                .as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2), // persistent
        )
        .await
        .map_err(|err| {
            tracing::error!(
                error = %err,
                "Failed to publish member joined event"
            );
            CommunityError::Internal
        })?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn join_community(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(community_id): Path<String>,
) -> Result<impl IntoResponse, CommunityError> {
    claims.ensure_active()?;
    let community = db::get_community_with_settings(&state.db, &community_id).await?;

    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };
    let member = db::get_member(&state.db, &community_id, &claims.sub.clone()).await?;
    if member.is_some() {
        return Err(CommunityError::UserIsMember);
    }

    if community.is_paid {
        return Err(CommunityError::SubscriptionRequired);
    }

    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed start transaction"
        );
        CommunityError::Internal
    })?;
    let mut user = db::get_user(&state.db, &claims.sub).await?;

    if user.is_none() {
        community_shared::users::fetch_and_cache_user(
            &state.config.auth_service_url,
            &state.config.internal_secret,
            &claims.sub,
            &state.db,
        )
        .await?;
        user = db::get_user(&state.db, &claims.sub).await?;
        if user.is_none() {
            return Err(CommunityError::NotFound);
        }
    }

    let event = InAppEvent::MemberJoined {
        event_id: cuid2(),
        actor_id: claims.sub.clone(),
        actor_username: user
            .unwrap_or(model::User {
                id: claims.sub.clone(),
                username: "".to_string(),
                avatar_url: None,
                synced_at: chrono::NaiveDateTime::MIN,
            })
            .username,
        community_id: community_id.clone(),
        community_name: community.name.clone(),
        recipient_id: community.owner_id.clone(),
    };
    let mq = async || -> Result<(), CommunityError> {
        state
            .amqp
            .basic_publish(
                "app.events",                 // exchange
                "notification.member_joined", // routing key
                lapin::options::BasicPublishOptions::default(),
                serde_json::to_vec(&event)
                    .map_err(|_| CommunityError::Internal)?
                    .as_ref(),
                lapin::BasicProperties::default()
                    .with_content_type("application/json".into())
                    .with_delivery_mode(2), // persistent
            )
            .await
            .map_err(|err| {
                tracing::error!(
                    error = %err,
                    "Failed to publish member joined event"
                );
                CommunityError::Internal
            })?;
        Ok(())
    };
    if community.require_approval || community.is_private {
        mq().await?;
        tx.commit().await.map_err(|e| {
            tracing::error!(
                error = %e,
                "Failed to commit transaction"
            );
            CommunityError::Internal
        })?;
        return Ok(StatusCode::ACCEPTED);

        // db::add_member(&mut tx, &community_id, &claims.sub, "member", "pending").await?;
    }

    db::add_member(&mut tx, &community_id, &claims.sub, "member", "accepted").await?;
    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;
    mq().await?;

    Ok(StatusCode::OK)
}

pub async fn leave_community(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, CommunityError> {
    let community = db::get_community_with_settings(&state.db, &id).await?;

    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };

    let member = db::get_member(&state.db, &community.id, &claims.sub.clone()).await?;

    let Some(member) = member else {
        return Err(CommunityError::Forbidden);
    };
    if member.role == "owner" {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }

    let mut message = String::from("You have left the community.");

    if community.is_paid {
        let client = reqwest::Client::new();
        // a. check active subscription
        let check_res = client
            .get(&format!(
                "{}/internal/subscriptions/active",
                state.config.subscription_service_url
            ))
            .header("x-internal-secret", &state.config.internal_secret)
            .query(&[("user_id", &claims.sub), ("community_id", &id)])
            .send()
            .await;

        match check_res {
            Ok(res) if res.status().is_success() => {
                let val = res
                    .json::<serde_json::Value>()
                    .await
                    .unwrap_or(serde_json::Value::Null);

                // b. if active subscription found
                if !val.is_null() {
                    let cancel_res = client
                        .post(&format!(
                            "{}/internal/subscriptions/cancel",
                            state.config.subscription_service_url
                        ))
                        .header("x-internal-secret", &state.config.internal_secret)
                        .json(&serde_json::json!({
                            "user_id": claims.sub,
                            "community_id": id
                        }))
                        .send()
                        .await;

                    match cancel_res {
                        Ok(r) if r.status().is_success() => {
                            message = format!("You have left the community.",);
                            // let sub_val = r
                            //     .json::<serde_json::Value>()
                            //     .await
                            //     .unwrap_or(serde_json::Value::Null);
                            // if let Some(end_date) =
                            //     sub_val.get("current_period_end").and_then(|v| v.as_str())
                            // {
                            //     // return Ok((
                            //     //     StatusCode::OK,
                            //     //     axum::Json(serde_json::json!({ "message": message })),
                            //     // )
                            //     //     .into_response())
                            // }
                        }
                        Ok(r) => tracing::error!(
                            "Failed to cancel subscription during community leave, status: {}",
                            r.status()
                        ),
                        Err(e) => {
                            tracing::error!(error = %e, "Failed to cancel subscription during community leave")
                        }
                    }
                }
            }
            Ok(res) => {
                tracing::error!(
                    "Failed to check active subscription, status: {}",
                    res.status()
                );
            }
            Err(e) => {
                tracing::error!(error = %e, "Failed to check active subscription");
            }
        }
    }

    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed start transaction"
        );
        CommunityError::Internal
    })?;

    sqlx::query!(
        "DELETE FROM community.members where user_id = $1 AND community_id = $2",
        claims.sub.clone(),
        id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to delete community.member"
        );
        CommunityError::Internal
    })?;

    sqlx::query!(
        r#"
      	UPDATE community.communities SET member_count = member_count - 1 where id = $1 AND is_deleted = false
      "#,
        id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to update member count"
        );
        CommunityError::Internal
    })?;
    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;
    let event = InAppEvent::MemberLeavesCommunity {
        event_id: cuid::cuid2(),
        user_id: claims.sub,
        community_id: community.id,
        recipient_id: community.owner_id,
    };
    state
        .amqp
        .basic_publish(
            "app.events",                          // exchange
            "notification.member_leave_community", // routing key
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&event)
                .map_err(|_| CommunityError::Internal)?
                .as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2), // persistent
        )
        .await
        .map_err(|err| {
            tracing::error!(
                error = %err,
                "Failed to publish member joined event"
            );
            CommunityError::Internal
        })?;

    Ok((
        StatusCode::OK,
        axum::Json(serde_json::json!({ "message": message })),
    )
        .into_response())
}

pub async fn list_members(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(community_id): Path<String>,
    Query(pagination): Query<crate::dto::pagination::PaginationParams>,
) -> Result<impl IntoResponse, CommunityError> {
    let community = db::get_community_with_settings(&state.db, &community_id).await?;

    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };

    // verify membership
    let member = db::get_member(&state.db, &community_id, &claims.sub).await?;

    if let None = member {
        if community.is_private || community.is_paid {
            return Err(CommunityError::Forbidden);
        }
    }

    // fetch all members
    let members = db::get_members(&state.db, &community_id, pagination).await?;
    let next_cursor = members.last().map(|m| m.joined_at.to_string());

    let res = pagination::PaginatedResponse {
        data: members,
        next_cursor: next_cursor,
    };
    Ok(Json(res))
}

pub async fn update_member_role<'a>(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(community_id): Path<String>,
    extract::Json(body): Json<dto::UpdateMemberRole>,
) -> Result<Json<dto::Response<'a>>, CommunityError> {
    claims.ensure_active()?;
    let roles = ["member", "moderator"];
    let community_exists = db::verify_community_exists(&state.db, &community_id).await?;
    if !community_exists {
        return Err(CommunityError::NotFound);
    }

    // verify membership
    let member = db::get_member(&state.db, &community_id, &claims.sub)
        .await?
        .ok_or(CommunityError::Forbidden)?;

    if &member.role != "owner" {
        return Err(CommunityError::UserIsNotOwner);
    }

    // let member = db::get_member(&state.db, &community_id, &body.member_user_id)
    //     .await?
    //     .ok_or(CommunityError::UserIsNotMember)?;
    let role = roles
        .iter()
        .find(|r| *r == &body.role)
        .ok_or(CommunityError::RoleDoesNotExist)?;
    // update role
    db::update_member_role(&state.db, &community_id, &body.member_user_id, &role).await?;

    let event = InAppEvent::MemberRoleChange {
        event_id: cuid::cuid2(),
        role: body.role,
        community_id: community_id,
        recipient_id: body.member_user_id,
    };
    state
        .amqp
        .basic_publish(
            "app.events",
            "notification.member_role_change",
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&event)
                .map_err(|err| {
                    tracing::error!(
                        error = %err,
                        "Failed to serialize event"
                    );
                    CommunityError::Internal
                })?
                .as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2),
        )
        .await
        .map_err(|err| {
            tracing::error!(
                error = %err,
                "Failed to serialize event"
            );
            CommunityError::Internal
        })?;

    Ok(Json(dto::Response {
        status: "success",
        message: "Role updated",
    }))
}

pub async fn remove_member<'a>(
    State(state): State<Arc<AppState>>,
    Path(community_id): Path<String>,
    Path(member_user_id): Path<String>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<dto::Response<'a>>, CommunityError> {
    claims.ensure_active()?;
    let Some(community) = db::get_community_with_settings(&state.db, &community_id).await? else {
        return Err(CommunityError::NotFound);
    };
    // verify membership role
    let member = db::get_member(&state.db, &community_id, &claims.sub)
        .await?
        .ok_or(CommunityError::Forbidden)?;

    if &member.role != "owner" && &member.role != "moderator" {
        return Err(CommunityError::UserIsNotOwner);
    }

    db::get_member(&state.db, &community_id, &member_user_id)
        .await?
        .ok_or(CommunityError::UserIsNotMember)?;

    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed start transaction"
        );
        CommunityError::Internal
    })?;

    sqlx::query!(
        "DELETE FROM community.members where user_id = $1",
        member_user_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to insert community.member"
        );
        CommunityError::Internal
    })?;

    sqlx::query!(
        r#"
      	UPDATE community.communities SET member_count = member_count - 1 where id = $1 AND is_deleted = false
      "#,
        &community_id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to insert increment member"
        );
        CommunityError::Internal
    })?;
    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;
    let event = InAppEvent::MemberRemovedFromCommunity {
        event_id: cuid2(),
        user_id: member_user_id,
        community_id: community_id,
        recipient_id: community.owner_id,
    };
    state
        .amqp
        .basic_publish(
            "app.events",
            "notification.member_removed_from_community",
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&event)
                .map_err(|err| {
                    tracing::error!(
                        error = %err,
                        "Failed to serialize event"
                    );
                    CommunityError::Internal
                })?
                .as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2),
        )
        .await
        .map_err(|err| {
            tracing::error!(
                error = %err,
                "Failed to serialize event"
            );
            CommunityError::Internal
        })?;
    Ok(Json(dto::Response {
        status: "success",
        message: "Role updated",
    }))
}

pub async fn accept_invite<'a>(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path((community_id, member_id)): Path<(String, String)>,
) -> Result<Json<dto::Response<'a>>, CommunityError> {
    claims.ensure_active()?;
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed start transaction"
        );
        CommunityError::Internal
    })?;

    sqlx::query!(
        "UPDATE community.members SET STATE = 'accepted' WHERE community_id = $1 AND user_id = $2",
        community_id,
        member_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to update community.member"
        );
        CommunityError::Internal
    })?;

    sqlx::query!(
        r#"
      	UPDATE community.communities SET member_count = member_count + 1 where id = $1 AND is_deleted = false
      "#,
        &community_id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to insert increment member"
        );
        CommunityError::Internal
    })?;
    tx.commit().await.map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to commit transaction"
        );
        CommunityError::Internal
    })?;

    Ok(Json(dto::Response {
        status: "success",
        message: "Invite accepted",
    }))
}

pub async fn get_me(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
) -> Result<impl IntoResponse, CommunityError> {
    let user_joined_communities = sqlx::query!(
        "SELECT * FROM community.members
        left join community.communities on community.members.community_id = community.communities.id
        where community.members.user_id = $1 AND community.communities.is_deleted = false",
        &claims.sub,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to fetch user joined communities"
        );
        CommunityError::Internal
    })?;
    let user_joined_communities: Vec<dto::UserJoinedCommunity> = user_joined_communities
        .into_iter()
        .map(|r| dto::UserJoinedCommunity {
            community_id: r.community_id,
            community_name: r.name,
            community_slug: r.slug,
            community_avatar_url: r.avatar_url,
            role: r.role,
        })
        .collect();
    Ok(Json(user_joined_communities))
}

pub async fn verify_community(
    State(state): State<Arc<AppState>>,
    Path(community_id): Path<String>,
    headers: axum::http::header::HeaderMap,
) -> Result<impl IntoResponse, CommunityError> {
    let secret = headers
        .get("x-internal-secret")
        .and_then(|v| v.to_str().ok())
        .ok_or(CommunityError::Forbidden)?;
    if secret != state.config.internal_secret {
        return Err(CommunityError::Forbidden);
    }

    let community = db::get_community_with_settings(&state.db, &community_id).await?;
    let Some(community) = community else {
        return Err(CommunityError::NotFound);
    };

    Ok(Json(serde_json::json!({
        "id": community.id,
        "name": community.name,
        "slug": community.slug,
        "owner_id": community.owner_id,
    })))
}

#[axum::debug_handler]
pub async fn verify_community_owner(
    State(state): State<Arc<AppState>>,
    Path(community_id): Path<String>,
    headers: axum::http::header::HeaderMap,
) -> Result<impl IntoResponse, CommunityError> {
    let secret = headers
        .get("x-internal-secret")
        .and_then(|v| v.to_str().ok())
        .ok_or(CommunityError::Forbidden)?;
    if secret != state.config.internal_secret {
        return Err(CommunityError::Forbidden);
    }

    let community = db::get_community_with_settings(&state.db, &community_id).await?;

    if community.is_none() {
        return Err(CommunityError::NotFound);
    }
    let community = community.unwrap();

    Ok(Json(serde_json::json!({ "id": community.id })))
}

pub async fn get_suggested_communities(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
) -> Result<impl IntoResponse, CommunityError> {
    let communities = db::get_suggested_communities(&state.db, &claims.sub, 5).await?;
    let ids: Vec<String> = communities.iter().map(|c| c.id.clone()).collect();
    let tags_map = db::get_tags_for_communities(&state.db, &ids).await?;

    let dtos: Vec<dto::Community> = communities
        .into_iter()
        .map(|c| {
            let tags = tags_map.get(&c.id).cloned().unwrap_or_default();
            dto::Community {
                id: c.id,
                name: c.name,
                slug: c.slug,
                description: c.description,
                avatar_url: c.avatar_url,
                banner_url: c.banner_url,
                member_count: c.member_count,
                is_private: c.is_private,
                is_paid: c.is_paid,
                is_member: false,
                pending_approval: false,
                role: None,
                settings: None,
                tags,
                created_at: c.created_at,
            }
        })
        .collect();
    Ok(Json(dtos))
}

pub async fn get_active_communities(
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, CommunityError> {
    let communities = db::get_active_communities(&state.db, 5).await?;
    let ids: Vec<String> = communities.iter().map(|c| c.id.clone()).collect();
    let tags_map = db::get_tags_for_communities(&state.db, &ids).await?;

    let dtos: Vec<dto::Community> = communities
        .into_iter()
        .map(|c| {
            let tags = tags_map.get(&c.id).cloned().unwrap_or_default();
            dto::Community {
                id: c.id,
                name: c.name,
                slug: c.slug,
                description: c.description,
                avatar_url: c.avatar_url,
                banner_url: c.banner_url,
                member_count: c.member_count,
                is_private: c.is_private,
                is_paid: c.is_paid,
                is_member: false,
                pending_approval: false,
                role: None,
                settings: None,
                tags,
                created_at: c.created_at,
            }
        })
        .collect();
    Ok(Json(dtos))
}

#[derive(serde::Deserialize)]
pub struct ExploreQuery {
    pub tag: Option<String>,
}

pub async fn get_explore_feed(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ExploreQuery>,
) -> Result<impl IntoResponse, CommunityError> {
    let trending = db::get_trending_communities(&state.db, 10).await?;
    let tag_sections = db::get_communities_by_tag_sections(&state.db, query.tag.as_deref()).await?;

    let response = dto::ExploreResponseDto {
        trending,
        tag_sections,
    };

    Ok(Json(response))
}

pub async fn get_admin_community_metrics(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
) -> Result<impl IntoResponse, CommunityError> {
    let metrics = db::get_admin_community_metrics(&state.db).await?;
    Ok(Json(metrics))
}

#[derive(serde::Deserialize)]
pub struct AdminCommunitiesQuery {
    pub search: Option<String>,
}

pub async fn get_admin_communities(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
    Query(query): Query<AdminCommunitiesQuery>,
) -> Result<impl IntoResponse, CommunityError> {
    let communities = db::get_admin_communities(&state.db, query.search.as_deref()).await?;
    Ok(Json(communities))
}

pub async fn update_community_privacy(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
    Path(community_id): Path<String>,
    Json(payload): Json<dto::UpdateCommunityPrivacyDto>,
) -> Result<impl IntoResponse, CommunityError> {
    let updated = db::update_community_privacy(&state.db, &community_id, payload.is_private).await?;
    if updated {
        Ok(StatusCode::OK)
    } else {
        Err(CommunityError::NotFound)
    }
}

pub async fn delete_community_admin(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
    Path(community_id): Path<String>,
) -> Result<impl IntoResponse, CommunityError> {
    let deleted = db::delete_community_admin(&state.db, &community_id).await?;
    if deleted {
        Ok(StatusCode::OK)
    } else {
        Err(CommunityError::NotFound)
    }
}

pub async fn search_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<dto::SearchQuery>,
) -> Result<impl IntoResponse, CommunityError> {
    let q = query.q.unwrap_or_default();
    if q.trim().is_empty() {
        return Ok(Json(dto::GlobalSearchResultDto {
            communities: vec![],
            posts: vec![],
        }));
    }

    let results = db::search_communities_and_posts(&state.db, &q).await?;
    Ok(Json(results))
}

