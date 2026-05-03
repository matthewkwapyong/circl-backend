pub mod model;
use model::ProcessedEvent;
use sqlx;
use sqlx::PgPool;

use crate::error::NotificationError;

pub async fn get_processed_event(
    pool: &PgPool,
    event_id: &String,
) -> Result<Option<ProcessedEvent>, NotificationError> {
    let result = sqlx::query_as!(
        ProcessedEvent,
        "SELECT * FROM notification.processed_events WHERE event_id = $1",
        event_id
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to get processed event");
        NotificationError::DatabaseError
    })?;
    Ok(result)
}
