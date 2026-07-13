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

struct HeaderExtractor<'a>(&'a axum::http::HeaderMap);
impl<'a> opentelemetry::propagation::Extractor for HeaderExtractor<'a> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|v| v.to_str().ok())
    }
    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(|k| k.as_str()).collect()
    }
}

use crate::consumer::dto::Notification;

#[derive(Deserialize)]
pub struct PaginationQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Serialize)]
pub struct PaginatedNotifications {
    pub data: Vec<Notification>,
    pub next_cursor: Option<String>,
    pub has_more: bool,
}

#[derive(Serialize)]
pub struct UnreadCount {
    pub count: i64,
}

#[tracing::instrument(skip(state, claims, headers, query))]
pub async fn list_notifications(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    headers: axum::http::HeaderMap,
    Query(query): Query<PaginationQuery>,
) -> Result<Json<PaginatedNotifications>, InappError> {
    use tracing_opentelemetry::OpenTelemetrySpanExt;
    let parent_cx = opentelemetry::global::get_text_map_propagator(|propagator| {
        propagator.extract(&HeaderExtractor(&headers))
    });
    tracing::Span::current().set_parent(parent_cx);
    
    let limit = query.limit.unwrap_or(20).min(100);
    let fetch_limit = limit + 1;

    let mut conn = state.db.acquire().await.map_err(|_| InappError::Internal)?;

    let notifications = match query.cursor {
        None => sqlx::query_as!(
            Notification,
            r#"
                SELECT id, recipient_id, actor_id, type as "type!", meta_data, is_read, created_at
                FROM inapp.notifications_v2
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
            Notification,
            r#"
                SELECT id, recipient_id, actor_id, type as "type!", meta_data, is_read, created_at
                FROM inapp.notifications_v2
                WHERE recipient_id = $1
                AND (created_at, id) < (
                    SELECT created_at, id FROM inapp.notifications_v2 WHERE id = $2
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
    let mut data: Vec<Notification> = notifications.into_iter().take(limit as usize).collect();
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
        "SELECT COUNT(*) FROM inapp.notifications_v2 WHERE recipient_id = $1 AND is_read = false",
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
) -> Result<Json<Notification>, InappError> {
    let mut conn = state.db.acquire().await.map_err(|_| InappError::Internal)?;

    let notification = sqlx::query_as!(
        Notification,
        r#"
        UPDATE inapp.notifications_v2
        SET is_read = true
        WHERE id = $1 AND recipient_id = $2
        RETURNING id, recipient_id, actor_id, type as "type!", meta_data, is_read, created_at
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
        "UPDATE inapp.notifications_v2 SET is_read = true WHERE recipient_id = $1 AND is_read = false",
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
