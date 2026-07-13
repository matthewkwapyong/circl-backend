use lapin::{
    options::{
        BasicAckOptions, BasicConsumeOptions, BasicNackOptions, QueueBindOptions,
        QueueDeclareOptions,
    },
    types::{AMQPValue, FieldTable},
};
use shared::events::AppEvent;

use crate::error::CommunityError;
use crate::state::AppState;
use std::sync::Arc;
use tokio_stream::StreamExt;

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
        AMQPValue::LongString("community.subscriptions.dlq".into()),
    );
    channel
        .queue_declare(
            "community.subscriptions",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            args,
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare community.subscriptions queue");
            CommunityError::Internal
        });

    channel
        .queue_declare(
            "community.subscriptions.dlq",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare community.subscriptions.dlq");
            CommunityError::Internal
        })?;

    channel
        .queue_bind(
            "community.subscriptions",
            "app.events",
            "subscription.*",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to bind community.subscriptions");
            CommunityError::Internal
        })?;

    let mut consumer = channel
        .basic_consume(
            "community.subscriptions",
            "community-service-subscriptions",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start subscription consumer");
            CommunityError::Internal
        })?;

    tracing::info!("Community subscription consumer started");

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
            match process_subscription_message(&state, &delivery.data).await {
                Ok(_) => {
                    delivery.ack(BasicAckOptions::default()).await.ok();
                }
                Err(e) => {
                    tracing::error!(error = %e, "Failed to process subscription message");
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

async fn process_subscription_message(
    state: &Arc<AppState>,
    data: &[u8],
) -> Result<(), CommunityError> {
    let event: AppEvent = serde_json::from_slice(data).map_err(|e| {
        tracing::error!(error = %e, "Failed to parse subscription event");
        CommunityError::Internal
    })?;

    match event {
        AppEvent::SubscriptionActivated {
            user_id,
            community_id,
            ..
        } => {
            handle_subscription_activated(state, &user_id, &community_id).await?;
        }
        AppEvent::SubscriptionExpired {
            user_id,
            community_id,
            ..
        } => {
            // remove from community.members
            sqlx::query!(
                "DELETE FROM community.members
                 WHERE user_id = $1 AND community_id = $2",
                user_id,
                community_id,
            )
            .execute(&state.db)
            .await
            .map_err(|_| CommunityError::Internal)?;
        }
        AppEvent::SubscriptionCancelled { user_id, community_id, .. } => {
            sqlx::query!(
                "DELETE FROM community.members WHERE user_id = $1 AND community_id = $2",
                user_id,
                community_id
            )
            .execute(&state.db)
            .await
            .map_err(|_| CommunityError::Internal)?;
        }
        AppEvent::SubscriptionPaymentFailed { user_id, community_id, .. } => {
            sqlx::query!(
                "DELETE FROM community.members WHERE user_id = $1 AND community_id = $2",
                user_id,
                community_id
            )
            .execute(&state.db)
            .await
            .map_err(|_| CommunityError::Internal)?;
        }
        _ => {
            // unknown event type — ACK and skip
        }
    }

    Ok(())
}

async fn handle_subscription_activated(
    state: &Arc<AppState>,
    user_id: &str,
    community_id: &str,
) -> Result<(), CommunityError> {
    let mut conn = state.db.acquire().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to acquire db connection");
        CommunityError::Internal
    })?;

    sqlx::query!(
        r#"
        INSERT INTO community.members (community_id, user_id, role, state, joined_at)
        VALUES ($1, $2, 'member', 'accepted', now())
        ON CONFLICT (community_id, user_id)
        DO UPDATE SET role = 'member', state = 'accepted'
        "#,
        community_id,
        user_id,
    )
    .execute(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            user_id = %user_id,
            community_id = %community_id,
            "Failed to insert member on subscription activated"
        );
        CommunityError::Internal
    })?;
    sqlx::query!(
        r#"
      	UPDATE community.communities SET member_count = member_count + 1 where id = $1 AND is_deleted = false
      "#,
        community_id,
    )
    .execute(conn.as_mut())
    .await
    .map_err(|e| {
        tracing::error!(
            error = %e,
            "Failed to insert community.member"
        );
        CommunityError::Internal
    })?;

    tracing::info!(
        user_id = %user_id,
        community_id = %community_id,
        "Member added via subscription activation"
    );

    Ok(())
}
