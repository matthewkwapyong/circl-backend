use crate::state::AppState;
use shared::events::AppEvent;

use crate::community::db;
use lapin::{
    options::{BasicAckOptions, BasicConsumeOptions, QueueBindOptions, QueueDeclareOptions},
    types::FieldTable,
};
use std::sync::Arc;
use tokio_stream::StreamExt;

pub async fn start_consumer(app_state: Arc<AppState>) {
    let channel = &app_state.amqp;

    let queue = channel
        .queue_declare(
            "community_service_subscriptions",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await
        .expect("Failed to declare queue");

    // Bind for subscription.* events
    channel
        .queue_bind(
            queue.name().as_str(),
            "app.events",
            "subscription.*",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .expect("Failed to bind queue");

    let mut consumer = channel
        .basic_consume(
            queue.name().as_str(),
            "community_service_subscription_consumer",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await
        .expect("Failed to create consumer");

    tracing::info!("Started RabbitMQ consumer for subscription events");

    while let Some(delivery_result) = consumer.next().await {
        match delivery_result {
            Ok(delivery) => {
                if let Ok(event) = serde_json::from_slice::<AppEvent>(&delivery.data) {
                    tracing::info!("Received event: {:?}", event);
                    handle_event(&app_state, &event).await;
                } else {
                    tracing::error!("Failed to parse AppEvent");
                }

                let _ = delivery.ack(BasicAckOptions::default()).await;
            }
            Err(e) => {
                tracing::error!("Consumer error: {:?}", e);
            }
        }
    }
}

async fn handle_event(state: &Arc<AppState>, event: &AppEvent) {
    match event {
        AppEvent::SubscriptionActivated {
            user_id,
            community_id,
            ..
        } => {
            if let Err(e) =
                db::upsert_paid_member(&state.db, community_id, user_id, "member", "approved").await
            {
                tracing::error!("Failed to upsert paid member: {:?}", e);
            }
        }
        AppEvent::SubscriptionCancelled {
            user_id,
            community_id,
            ..
        } => {
            tracing::info!(
                "Subscription cancelled for user {} in community {}. Access remains until period end.",
                user_id,
                community_id
            );
        }
        AppEvent::SubscriptionPaymentFailed {
            user_id,
            community_id,
            ..
        } => {
            tracing::info!(
                "Subscription payment failed for user {} in community {}. Waiting for retry or cancellation.",
                user_id,
                community_id
            );
        }
        AppEvent::SubscriptionExpired {
            user_id,
            community_id,
            ..
        } => {
            tracing::info!(
                "Subscription expired for user {} in community {}. Removing from community.",
                user_id,
                community_id
            );
            if let Err(e) = db::remove_member(&state.db, community_id, user_id).await {
                tracing::error!("Failed to remove expired member: {:?}", e);
            }
        }
        _ => {
            tracing::debug!("Ignored event");
        }
    }
}


