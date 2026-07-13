pub mod handlers;
pub mod dto;
use crate::error::InappError;
use crate::state::AppState;
use futures_util::StreamExt;
use lapin::{
    options::{
        BasicAckOptions, BasicConsumeOptions, BasicNackOptions,
        QueueBindOptions, QueueDeclareOptions,
    },
    types::{AMQPValue, FieldTable},
};
use std::sync::Arc;

pub async fn start(state: Arc<AppState>) -> Result<(), InappError> {
    let channel = &state.amqp;

    // declare main queue with DLQ args
    let mut args = FieldTable::default();
    args.insert(
        "x-dead-letter-exchange".into(),
        AMQPValue::LongString("".into()),
    );
    args.insert(
        "x-dead-letter-routing-key".into(),
        AMQPValue::LongString("notification.inapp.dlq".into()),
    );

    channel
        .queue_declare(
            "notification.inapp",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            args,
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare notification.inapp queue");
            InappError::Internal
        })?;

    channel
        .queue_declare(
            "notification.inapp.dlq",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare notification.inapp.dlq");
            InappError::Internal
        })?;

    channel
        .queue_bind(
            "notification.inapp",
            "app.events",
            "notification.*",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to bind notification.inapp");
            InappError::Internal
        })?;

    let mut consumer = channel
        .basic_consume(
            "notification.inapp",
            "inapp-notification-service",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start inapp consumer");
            InappError::Internal
        })?;

    tracing::info!("Inapp notification consumer started");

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
            match handlers::process_message(&state, &delivery.data).await {
                Ok(_) => {
                    delivery.ack(BasicAckOptions::default()).await.ok();
                }
                Err(e) => {
                    tracing::error!(error = %e, "Failed to process inapp message");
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