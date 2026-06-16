use crate::shared as subscription_shared;
use crate::state::AppState;
use crate::subscription::model::Subscription;
use crate::{error::SubscriptionError, paystack};

use lapin::{
    options::{
        BasicAckOptions, BasicConsumeOptions, BasicNackOptions, QueueBindOptions,
        QueueDeclareOptions,
    },
    types::{AMQPValue, FieldTable},
};
use shared::events::AppEvent;
use std::sync::Arc;
use tokio_stream::StreamExt;

pub async fn start(state: Arc<AppState>) -> Result<(), SubscriptionError> {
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
            "subscription.communities",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            args,
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare community.deletions queue");
            SubscriptionError::Internal
        })?;

    // declare DLQ
    channel
        .queue_declare(
            "subscription.communities.dlq",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare community.deletions.dlq");
            SubscriptionError::Internal
        })?;

    // bind to community.* pattern
    channel
        .queue_bind(
            "subscription.communities",
            "app.events",
            "community.*",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to bind community.deletions");
            SubscriptionError::Internal
        })?;

    // start consuming
    let mut consumer = channel
        .basic_consume(
            "subscription.communities",
            "community-service-deletions",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start deletion consumer");
            SubscriptionError::Internal
        })?;

    tracing::info!("subscription deletion consumer started");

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
) -> Result<(), SubscriptionError> {
    let event: AppEvent = serde_json::from_slice(data).map_err(|e| {
        tracing::error!(error = %e, "Failed to parse deletion event");
        SubscriptionError::Internal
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
) -> Result<(), SubscriptionError> {
    let mut conn = state
        .db
        .acquire()
        .await
        .map_err(|_| SubscriptionError::Internal)?;

    let active_subs = sqlx::query!(
        "SELECT * FROM subscription.subscriptions WHERE community_id = $1 AND status = ANY($2)",
        community_id,
        &vec![
            "active".to_string(),
            "past_due".to_string(),
            "pending".to_string()
        ]
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to parse deletion event");
        SubscriptionError::Internal
    })?;

    let client = reqwest::Client::new();
    for sub in active_subs {
        if let (Some(code), Some(token)) = (
            sub.paystack_subscription_code.clone(),
            sub.paystack_email_token.clone(),
        ) {
            let client = reqwest::Client::new();
            match paystack::client::PaystackClient::disable_subscription(
                client,
                &state.config.paystack_secret_key,
                code,
                token,
            )
            .await
            {
                Ok(_) => {}
                Err(_) => {
                    tracing::error!("Error while disabling subsctiption");
                }
            };
        } else {
            tracing::warn!(
                "Subscription {} is active but missing paystack codes",
                sub.id
            );
        }

        let mut tx = state
            .db
            .begin()
            .await
            .map_err(|_| SubscriptionError::Internal)?;

        let updated_sub = sqlx::query_as!(
            Subscription,
            r#"
            UPDATE subscription.subscriptions
            SET status = 'cancelled', cancelled_at = now(), updated_at = now()
            WHERE id = $1
            RETURNING *
            "#,
            sub.id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| {
            tracing::error!(error=%e, "Failed to update subscription");
            SubscriptionError::Internal
        })?;
        let user = subscription_shared::get_user_auth_service(
            &client,
            &state.config.auth_service_url,
            &state.config.internal_secret,
            &sub.user_id,
        )
        .await
        .unwrap_or(subscription_shared::InternalUserDto {
            id: sub.user_id.to_string(),
            username: None,
            email: "".to_string(),
        });
        let community = subscription_shared::get_community(
            &client,
            &state.config.community_service_url,
            &state.config.internal_secret,
            &sub.community_id,
        )
        .await
        .unwrap_or(subscription_shared::InternalCommunityDto {
            id: sub.community_id.clone(),
            name: "".to_string(),
            slug: "".to_string(),
            owner_id: "".to_string(),
        });

        let event = shared::events::AppEvent::SubscriptionCancelled {
            event_id: cuid::cuid2(),
            user_id: sub.user_id.clone(),
            email: user.email,
            community_id: sub.community_id,
            community_name: community.name,
            access_until: updated_sub
                .current_period_end
                .map(|dt| dt.to_string())
                .unwrap_or_default(),
        };

        state
            .amqp
            .basic_publish(
                "app.events",
                "subscription.cancelled",
                lapin::options::BasicPublishOptions::default(),
                serde_json::to_vec(&event).unwrap().as_ref(),
                lapin::BasicProperties::default()
                    .with_content_type("application/json".into())
                    .with_delivery_mode(2),
            )
            .await
            .map_err(|e| {
                tracing::error!(error=%e, "Failed to publish subscription.cancelled");
                SubscriptionError::Internal
            })?;
        tx.commit().await.map_err(|_| SubscriptionError::Internal)?;
    }

    // 1. fetch all media URLs before deleting

    Ok(())
}
