use crate::error::SubscriptionError;
use crate::paystack::client::PaystackClient;
use crate::state::AppState;

use lapin::{
    options::{
        BasicAckOptions, BasicConsumeOptions, BasicNackOptions, QueueBindOptions,
        QueueDeclareOptions,
    },
    types::{AMQPValue, FieldTable},
};
use serde::Deserialize;
use std::sync::Arc;
use tokio_stream::StreamExt;

#[derive(Deserialize, Debug)]
struct UserStatusEvent {
    user_id: String,
    status: String,
}

pub async fn start(state: Arc<AppState>) -> Result<(), SubscriptionError> {
    let channel = &state.amqp;

    let mut args = FieldTable::default();
    args.insert(
        "x-dead-letter-exchange".into(),
        AMQPValue::LongString("".into()),
    );
    args.insert(
        "x-dead-letter-routing-key".into(),
        AMQPValue::LongString("subscription.user_status.dlq".into()),
    );

    channel
        .queue_declare(
            "subscription.user_status",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            args,
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare subscription.user_status queue");
            SubscriptionError::Internal
        })?;

    channel
        .queue_declare(
            "subscription.user_status.dlq",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to declare subscription.user_status.dlq");
            SubscriptionError::Internal
        })?;

    channel
        .queue_bind(
            "subscription.user_status",
            "app.events",
            "user.suspended",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to bind user.suspended routing key");
            SubscriptionError::Internal
        })?;

    channel
        .queue_bind(
            "subscription.user_status",
            "app.events",
            "user.unsuspended",
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to bind user.unsuspended routing key");
            SubscriptionError::Internal
        })?;

    let mut consumer = channel
        .basic_consume(
            "subscription.user_status",
            "",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start user status consumer");
            SubscriptionError::Internal
        })?;

    tracing::info!("user_status consumer started");

    while let Some(delivery) = consumer.next().await {
            match delivery {
                Ok(delivery) => {
                    let routing_key = delivery.routing_key.as_str();
                    let payload: Result<UserStatusEvent, _> = serde_json::from_slice(&delivery.data);

                    match payload {
                        Ok(event) => {
                            let client = reqwest::Client::new();
                            let secret_key = &state.config.paystack_secret_key;

                            if routing_key == "user.suspended" || event.status == "suspended" {
                                struct SubData {
                                    id: String,
                                    paystack_subscription_code: Option<String>,
                                    paystack_email_token: Option<String>,
                                }

                                let subs = sqlx::query_as!(
                                    SubData,
                                    r#"SELECT id, paystack_subscription_code, paystack_email_token
                                       FROM subscription.subscriptions
                                       WHERE user_id = $1 AND status = 'active'"#,
                                    event.user_id
                                )
                                .fetch_all(&state.db)
                                .await;

                                if let Ok(subs) = subs {
                                    for sub in subs {
                                        if let (Some(code), Some(token)) =
                                            (sub.paystack_subscription_code, sub.paystack_email_token)
                                        {
                                            let _ = PaystackClient::disable_subscription(
                                                client.clone(),
                                                secret_key,
                                                code,
                                                token,
                                            )
                                            .await;
                                        }

                                        let _ = sqlx::query!(
                                            "UPDATE subscription.subscriptions SET status = 'cancelled', updated_at = now() WHERE id = $1",
                                            sub.id
                                        )
                                        .execute(&state.db)
                                        .await;
                                    }
                                }
                            } else if routing_key == "user.unsuspended" || event.status == "active" {
                                struct SubData {
                                    id: String,
                                    paystack_subscription_code: Option<String>,
                                    paystack_email_token: Option<String>,
                                }

                                let subs = sqlx::query_as!(
                                    SubData,
                                    r#"SELECT id, paystack_subscription_code, paystack_email_token
                                       FROM subscription.subscriptions
                                       WHERE user_id = $1 AND status = 'cancelled'"#,
                                    event.user_id
                                )
                                .fetch_all(&state.db)
                                .await;

                                if let Ok(subs) = subs {
                                    for sub in subs {
                                        if let (Some(code), Some(token)) =
                                            (sub.paystack_subscription_code, sub.paystack_email_token)
                                        {
                                            let _ = PaystackClient::enable_subscription(
                                                client.clone(),
                                                secret_key,
                                                code,
                                                token,
                                            )
                                            .await;
                                        }

                                        let _ = sqlx::query!(
                                            "UPDATE subscription.subscriptions SET status = 'active', updated_at = now() WHERE id = $1",
                                            sub.id
                                        )
                                        .execute(&state.db)
                                        .await;
                                    }
                                }
                            }

                            let _ = delivery.ack(BasicAckOptions::default()).await;
                        }
                        Err(e) => {
                            tracing::error!("Failed to parse user status event: {}", e);
                            let _ = delivery.nack(BasicNackOptions {
                                requeue: false,
                                ..Default::default()
                            }).await;
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("User status consumer error: {}", e);
                }
            }
        }

    Ok(())
}
