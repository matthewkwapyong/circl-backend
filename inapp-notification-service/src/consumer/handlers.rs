use crate::error::InappError;
use crate::state::AppState;
use cuid;
use serde_json::Value;
use shared::inapp_events::InAppEvent;
use std::sync::Arc;
pub async fn process_message(state: &Arc<AppState>, data: &[u8]) -> Result<(), InappError> {
    println!("\n\n\n\n\n\n\n\n\n Message");
    // 1. parse event
    let event: InAppEvent = serde_json::from_slice(data).map_err(|e| {
        tracing::error!(error = %e, "Failed to parse inapp event");
        InappError::Internal
    })?;

    // 2. extract event_id
    let event_id = match &event {
        InAppEvent::PostLiked { event_id, .. } => event_id.clone(),
        InAppEvent::PostCommented { event_id, .. } => event_id.clone(),
        InAppEvent::CommentReplied { event_id, .. } => event_id.clone(),
        InAppEvent::CommentLiked { event_id, .. } => event_id.clone(),
        InAppEvent::MemberJoined { event_id, .. } => event_id.clone(),
        _ => return Ok(()), // not an inapp event, skip
    };

    // 3. idempotency check
    let mut conn = state.db.acquire().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to acquire db connection");
        InappError::Internal
    })?;

    let already_processed = sqlx::query!(
        "SELECT id FROM inapp.processed_events WHERE event_id = $1",
        event_id,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to check processed events");
        InappError::Internal
    })?;

    if already_processed.is_some() {
        tracing::info!(event_id = %event_id, "Inapp event already processed, skipping");
        return Ok(());
    }

    // 4. build notification from event
    let (recipient_id, actor_id, r#type, meta_data) = match &event {
        InAppEvent::PostLiked {
            actor_username,
            post_id,
            post_title,
            community_slug,
            recipient_id,
            actor_id,
            ..
        } => (
            recipient_id.clone(),
            actor_id.clone(),
            "post_liked".to_string(),
            serde_json::to_value(crate::consumer::dto::PostLikedMetadata {
                actor_username: actor_username.clone(),
                post_id: post_id.clone(),
                post_title: post_title.clone(),
                community_slug: community_slug.clone(),
            }).unwrap(),
        ),
        InAppEvent::PostCommented {
            actor_username,
            post_id,
            post_title,
            comment_id,
            community_slug,
            recipient_id,
            comment_preview,
            actor_id,
            ..
        } => (
            recipient_id.clone(),
            actor_id.clone(),
            "post_commented".to_string(),
            serde_json::to_value(crate::consumer::dto::PostCommentedMetadata {
                actor_username: actor_username.clone(),
                post_id: post_id.clone(),
                post_title: post_title.clone(),
                comment_id: comment_id.clone(),
                comment_preview: comment_preview.clone(),
                community_slug: community_slug.clone(),
            }).unwrap(),
        ),

        InAppEvent::CommentReplied {
            actor_username,
            comment_id,
            post_id,
            community_slug,
            recipient_id,
            actor_id,
            comment_preview,
            parent_comment_id,
            ..
        } => (
            recipient_id.clone(),
            actor_id.clone(),
            "comment_replied".to_string(),
            serde_json::to_value(crate::consumer::dto::CommentRepliedMetadata {
                actor_username: actor_username.clone(),
                comment_id: comment_id.clone(),
                comment_preview: comment_preview.clone(),
                parent_comment_id: parent_comment_id.clone(),
                post_id: post_id.clone(),
                community_slug: community_slug.clone(),
            }).unwrap(),
        ),

        InAppEvent::CommentLiked {
            actor_username,
            comment_id,
            post_id,
            community_slug,
            recipient_id,
            actor_id,
            comment_preview,
            ..
        } => (
            recipient_id.clone(),
            actor_id.clone(),
            "comment_liked".to_string(),
            serde_json::to_value(crate::consumer::dto::CommentLikedMetadata {
                actor_username: actor_username.clone(),
                comment_id: comment_id.clone(),
                comment_preview: comment_preview.clone(),
                post_id: post_id.clone(),
                community_slug: community_slug.clone(),
            }).unwrap(),
        ),

        InAppEvent::MemberJoined {
            actor_username,
            community_id,
            community_name,
            recipient_id,
            actor_id,
            ..
        } => (
            recipient_id.clone(),
            actor_id.clone(),
            "member_joined".to_string(),
            serde_json::to_value(crate::consumer::dto::MemberJoinedMetadata {
                actor_username: actor_username.clone(),
                community_id: community_id.clone(),
                community_name: community_name.clone(),
            }).unwrap(),
        ),

        _ => return Ok(()),
    };

    // 5. insert into DB
    let inserted = sqlx::query_as!(
        crate::consumer::dto::Notification,
        r#"
        INSERT INTO inapp.notifications_v2
        (id, recipient_id, actor_id, type, meta_data, is_read, created_at)
        VALUES ($1, $2, $3, $4, $5, false, now())
        RETURNING id, recipient_id, actor_id, type as "type!", is_read, created_at, meta_data
        "#,
        cuid::cuid2(),
        recipient_id,
        actor_id,
        r#type,
        meta_data
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to insert notification");
        InappError::Internal
    })?;

    // 6. push to WebSocket if user is connected
    let payload_str = serde_json::to_string(&inserted).unwrap();
    state
        .connections
        .send(&inserted.recipient_id, &payload_str);

    // 7. mark event as processed
    sqlx::query!(
        "INSERT INTO inapp.processed_events (id, event_id, processed_at) VALUES ($1, $2, now())",
        cuid::cuid2(),
        event_id,
    )
    .execute(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to mark event as processed");
        InappError::Internal
    })?;

    tracing::info!(
        event_id = %event_id,
        recipient_id = %inserted.recipient_id,
        "Inapp notification sent"
    );

    Ok(())
}
