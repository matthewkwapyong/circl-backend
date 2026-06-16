use lapin::{
    options::{
        BasicAckOptions, BasicConsumeOptions, BasicNackOptions, QueueBindOptions,
        QueueDeclareOptions,
    },
    types::{AMQPValue, FieldTable},
};
use shared::events::AppEvent;
use std::sync::Arc;
use crate::state::AppState;
use crate::error::CommunityError;
use tokio_stream::StreamExt;

use crate::community_shared;

pub async fn start(state: Arc<AppState>) -> Result<(), CommunityError> {
    let channel = &state.amqp;

    // declare main queue with DLQ args
    let mut args = FieldTable::default();
    args.insert(
        "x-dead-letter-exchange".into(),
        AMQPValue::LongString("".into()),
    );
    args.insert(
        "x-dead-letter-routing-key".into(),
        AMQPValue::LongString("community.deletions.dlq".into()),
    );

    channel
        .queue_declare(
            "community.deletions",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            args,
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare community.deletions queue");
            CommunityError::Internal
        })?;

    // declare DLQ
    channel
        .queue_declare(
            "community.deletions.dlq",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare community.deletions.dlq");
            CommunityError::Internal
        })?;

    // bind to community.* pattern
    channel
        .queue_bind(
            "community.deletions",
            "app.events",
            "community.*",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to bind community.deletions");
            CommunityError::Internal
        })?;

    // start consuming
    let mut consumer = channel
        .basic_consume(
            "community.deletions",
            "community-service-deletions",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start deletion consumer");
            CommunityError::Internal
        })?;

    tracing::info!("Community deletion consumer started");

    while let Some(delivery) = consumer.next().await {
        let delivery = match delivery {
            Ok(d) => d,
            Err(e) => {
                tracing::error!(error = %e, "Failed to receive delivery");
                continue;
            }
        };

        let state = Arc::clone(&state);

        tokio::spawn(async move {
            match process_deletion_message(&state, &delivery.data).await {
                Ok(_) => {
                    delivery.ack(BasicAckOptions::default()).await.ok();
                }
                Err(e) => {
                    tracing::error!(error = %e, "Failed to process deletion message");
                    delivery
                        .nack(BasicNackOptions {
                            requeue: false,
                            ..Default::default()
                        })
                        .await
                        .ok();
                }
            }
        });
    }

    Ok(())
}

async fn process_deletion_message(
    state: &Arc<AppState>,
    data: &[u8],
) -> Result<(), CommunityError> {
    let event: AppEvent = serde_json::from_slice(data).map_err(|e| {
        tracing::error!(error = %e, "Failed to parse deletion event");
        CommunityError::Internal
    })?;

    match event {
        AppEvent::CommunityDeletionRequested { community_id, .. } => {
            handle_community_deletion(state, &community_id).await?;
        }
        _ => {
            // unknown event — ACK and skip
        }
    }

    Ok(())
}

async fn handle_community_deletion(
    state: &Arc<AppState>,
    community_id: &str,
) -> Result<(), CommunityError> {
    let mut conn = state
        .db
        .acquire()
        .await
        .map_err(|_| CommunityError::Internal)?;

    // 1. fetch all media URLs before deleting
    let media_urls = sqlx::query!(
        r#"
        SELECT pm.id
        FROM community.post_media pm
        JOIN community.posts p ON p.id = pm.post_id
        WHERE p.community_id = $1
        "#,
        community_id,
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to fetch media urls");
        CommunityError::Internal
    })?;
    

    // 2. hard delete community (cascades everything)
    sqlx::query!(
        "DELETE FROM community.communities WHERE id = $1",
        community_id,
    )
    .execute(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to delete community");
        CommunityError::Internal
    })?;

    tracing::info!(
        community_id = %community_id,
        media_count = %media_urls.len(),
        "Community hard deleted"
    );

    // 3. delete media from R2 after DB commit
    // best effort — log failures but do not fail

    for i in media_urls {
        let g = community_shared::image::delete_file(&i.id, &state.s3).await;
        if let Err(e) = g {
            tracing::error!(error = %e, "Failed to delete media");
        }
    }

    Ok(())
}
