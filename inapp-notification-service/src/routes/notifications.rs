use crate::error::InappError;
use crate::jwt::Claims;
use crate::state::AppState;
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize, sqlx::FromRow)]
pub struct NotificationDto {
    pub id: String,
    pub recipient_id: String,
    pub actor_id: Option<String>,
    pub r#type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub community_id: Option<String>,
    pub message: String,
    pub is_read: bool,
    pub created_at: chrono::NaiveDateTime,
}

#[derive(Deserialize)]
pub struct PaginationQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Serialize)]
pub struct PaginatedNotifications {
    pub data: Vec<NotificationDto>,
    pub next_cursor: Option<String>,
    pub has_more: bool,
}

#[derive(Serialize)]
pub struct UnreadCount {
    pub count: i64,
}

pub async fn list_notifications(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<PaginationQuery>,
) -> Result<Json<PaginatedNotifications>, InappError> {
    
    let limit = query.limit.unwrap_or(20).min(100);
    let fetch_limit = limit + 1;

    let mut conn = state.db.acquire().await.map_err(|_| InappError::Internal)?;

    let notifications = match query.cursor {
        None => sqlx::query_as!(
            NotificationDto,
            r#"
                SELECT id, recipient_id, actor_id, type, entity_type,
                       entity_id, community_id, message, is_read, created_at
                FROM inapp.notifications
                WHERE recipient_id = $1
                ORDER BY created_at DESC, id DESC
                LIMIT $2
                "#,
            claims.sub,
            fetch_limit,
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to fetch notifications");
            InappError::Internal
        })?,
        Some(cursor) => sqlx::query_as!(
            NotificationDto,
            r#"
                SELECT id, recipient_id, actor_id, type, entity_type,
                       entity_id, community_id, message, is_read, created_at
                FROM inapp.notifications
                WHERE recipient_id = $1
                AND (created_at, id) < (
                    SELECT created_at, id FROM inapp.notifications WHERE id = $2
                )
                ORDER BY created_at DESC, id DESC
                LIMIT $3
                "#,
            claims.sub,
            cursor,
            fetch_limit,
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to fetch notifications with cursor");
            InappError::Internal
        })?,
    };

    let has_more = notifications.len() as i64 > limit;
    let mut data: Vec<NotificationDto> = notifications.into_iter().take(limit as usize).collect();
    let next_cursor = if has_more {
        data.last().map(|n| n.id.clone())
    } else {
        None
    };

    Ok(Json(PaginatedNotifications {
        data,
        next_cursor,
        has_more,
    }))
}

pub async fn unread_count(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<UnreadCount>, InappError> {
    let mut conn = state.db.acquire().await.map_err(|_| InappError::Internal)?;

    let count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM inapp.notifications WHERE recipient_id = $1 AND is_read = false",
        claims.sub,
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to count unread notifications");
        InappError::Internal
    })?
    .unwrap_or(0);

    Ok(Json(UnreadCount { count }))
}

pub async fn mark_read(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(notification_id): Path<String>,
) -> Result<Json<NotificationDto>, InappError> {
    let mut conn = state.db.acquire().await.map_err(|_| InappError::Internal)?;

    let notification = sqlx::query_as!(
        NotificationDto,
        r#"
        UPDATE inapp.notifications
        SET is_read = true
        WHERE id = $1 AND recipient_id = $2
        RETURNING id, recipient_id, actor_id, type, entity_type,
                  entity_id, community_id, message, is_read, created_at
        "#,
        notification_id,
        claims.sub,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to mark notification as read");
        InappError::Internal
    })?
    .ok_or(InappError::NotFound)?;

    Ok(Json(notification))
}

pub async fn mark_all_read(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
) -> Result<StatusCode, InappError> {
    let mut conn = state.db.acquire().await.map_err(|_| InappError::Internal)?;

    sqlx::query!(
        "UPDATE inapp.notifications SET is_read = true WHERE recipient_id = $1 AND is_read = false",
        claims.sub,
    )
    .execute(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to mark all notifications as read");
        InappError::Internal
    })?;

    Ok(StatusCode::OK)
}
// async fn ws(State(state): State<Arc<AppState>>, Extension(claims): Extension<Claims>) {}
