use super::process_message;
use crate::AppState;
use crate::error::NotificationError;
use std::sync::Arc;
use tokio_stream::StreamExt;

use lapin::{
    options::{BasicAckOptions, BasicConsumeOptions, BasicNackOptions},
    types::FieldTable,
};

pub async fn start_consumer(state: Arc<AppState>) -> Result<(), NotificationError> {
    let mut consumer = state
        .amqp_channel
        .basic_consume(
            "notification.email",
            "notification-service",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start consumer");
            NotificationError::Internal
        })?;

    tracing::info!("Notification service consuming from notification.email");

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
            match process_message(&state, &delivery.data).await {
                Ok(_) => {
                    delivery.ack(BasicAckOptions::default()).await.ok();
                }
                Err(_) => {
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
