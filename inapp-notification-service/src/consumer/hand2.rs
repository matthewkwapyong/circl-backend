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

    let mut payload: Value;
    // 4. build notification from event
    let notification = match &event {
        InAppEvent::PostLiked {
            actor_username,
            post_id,
            post_title,
            community_slug,
            recipient_id,
            actor_id,
            ..
        } => NotificationInsert {
            recipient_id: recipient_id.clone(),
            actor_id: Some(actor_id.clone()),
            notification_type: "post_liked".to_string(),
            entity_type: "post".to_string(),
            entity_id: post_id.clone(),
            community_id: Some(community_slug.clone()),
            post_id: Some(post_id.clone()),
            message: format!(
                "{} liked your post \"{}\"",
                actor_username,
                truncate(post_title, 50)
            ),
        },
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
        } => NotificationInsert {
            recipient_id: recipient_id.clone(),
            actor_id: Some(actor_id.clone()),
            notification_type: "post_commented".to_string(),
            entity_type: "comment".to_string(),
            entity_id: comment_id.clone(),
            community_id: Some(community_slug.clone()),
            post_id: Some(post_id.clone()),
            message: format!(
                r#"
            		{} commented on your post: "{}"
             "#,
                actor_username, comment_preview
            ),
        },

        InAppEvent::CommentReplied {
            actor_username,
            comment_id,
            post_id,
            community_slug,
            recipient_id,
            actor_id,
            comment_preview,
            ..
        } => NotificationInsert {
            recipient_id: recipient_id.clone(),
            actor_id: Some(actor_id.clone()),
            notification_type: "comment_replied".to_string(),
            entity_type: "comment".to_string(),
            entity_id: comment_id.clone(),
            community_id: Some(community_slug.clone()),
            post_id: Some(post_id.clone()),
            message: format!(
                "{} replied to your comment: \"{}\"",
                actor_username,
                truncate(comment_preview, 60)
            ),
        },

        InAppEvent::CommentLiked {
            actor_username,
            comment_id,
            post_id,
            community_slug,
            recipient_id,
            actor_id,
            comment_preview,
            ..
        } => NotificationInsert {
            recipient_id: recipient_id.clone(),
            actor_id: Some(actor_id.clone()),
            notification_type: "comment_liked".to_string(),
            entity_type: "comment".to_string(),
            entity_id: comment_id.clone(),
            community_id: Some(community_slug.clone()),
            post_id: Some(post_id.clone()),
            message: format!("{} liked your comment", actor_username),
        },

        InAppEvent::MemberJoined {
            actor_username,
            community_id,
            community_name,
            recipient_id,
            actor_id,
            ..
        } => NotificationInsert {
            recipient_id: recipient_id.clone(),
            actor_id: Some(actor_id.clone()),
            notification_type: "member_joined".to_string(),
            entity_type: "community".to_string(),
            entity_id: community_id.clone(),
            community_id: Some(community_id.clone()),
            post_id: None,
            message: format!(
                "{} joined your community \"{}\"",
                actor_username, community_name
            ),
        },

        _ => return Ok(()),
    };

    // 5. insert into DB
    let inserted = sqlx::query!(
        r#"
        INSERT INTO inapp.notifications
        (id, recipient_id, actor_id, type, entity_type, entity_id, community_id, message, is_read, created_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, false, now())
        RETURNING id, recipient_id, actor_id, type, entity_type, entity_id, community_id, message, is_read, created_at
        "#,
        cuid::cuid2(),
        notification.recipient_id,
        notification.actor_id,
        notification.notification_type,
        notification.entity_type,
        notification.entity_id,
        notification.community_id,
        notification.message,
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to insert notification");
        InappError::Internal
    })?;

    // 6. push to WebSocket if user is connected
    let mut payload = serde_json::json!({
        "id": inserted.id,
        "type": inserted.r#type,
        "message": inserted.message,
        "entity_type": inserted.entity_type,
        "entity_id": inserted.entity_id,
        "community_id": inserted.community_id,
        "actor_id": inserted.actor_id,
        "is_read": inserted.is_read,
        "created_at": inserted.created_at,
    });
    if let Some(ref post_id) = notification.post_id {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("post_id".to_string(), serde_json::json!(post_id));
        }
    }
    state
        .connections
        .send(&notification.recipient_id, &payload.to_string());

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
        recipient_id = %notification.recipient_id,
        "Inapp notification sent"
    );

    Ok(())
}

struct NotificationInsert {
    recipient_id: String,
    actor_id: Option<String>,
    notification_type: String,
    entity_type: String,
    entity_id: String,
    community_id: Option<String>,
    message: String,
    post_id: Option<String>,
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(max_chars).collect();
        format!("{}...", truncated)
    }
}
