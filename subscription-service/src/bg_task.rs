use anyhow::{Result};
use std::sync::Arc;
use sqlx;
use tracing;
use crate::state::AppState;

pub async fn start_cleanup_job(state: &Arc<AppState>) -> Result<()> {
    let conn = &state.db;
    let expired_subs = sqlx::query!(
        r#"
        SELECT user_id, community_id
       	FROM subscription.member_access
        WHERE has_access = true
        AND expires_at < now()
   "#
    )
    .fetch_all(conn)
    .await?;
    let len = expired_subs.len();

    for i in expired_subs {
        sqlx::query!(
            "UPDATE subscription.member_access SET has_access = FALSE where user_id = $1 and community_id = $2",
            i.user_id,
            i.community_id
        ).execute(conn).await?;

        let event = shared::events::AppEvent::SubscriptionExpired {
            event_id: cuid::cuid2(),
            user_id: i.user_id,
            community_id: i.community_id,
        };
        state
            .amqp
            .basic_publish(
                "app.events",
                "subscription.expired",
                lapin::options::BasicPublishOptions::default(),
                serde_json::to_vec(&event)?.as_ref(),
                lapin::BasicProperties::default()
                    .with_content_type("application/json".into())
                    .with_delivery_mode(2),
            )
            .await?;
    }
    tracing::info!("cleaned up {}", len);
    Ok(())
}
