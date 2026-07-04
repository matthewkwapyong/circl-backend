use crate::state::AppState;
use bigdecimal::BigDecimal;
use lapin::{options::*, types::FieldTable};
use shared::events::AppEvent;
use std::str::FromStr;
use std::sync::Arc;
use tokio_stream::StreamExt;

pub async fn start_consumer(state: Arc<AppState>) {
    let queue_name = "wallet_service_queue";

    // Declare the queue
    let _ = state
        .amqp_channel
        .queue_declare(
            queue_name,
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await;

    let events_to_bind = [
        "payment.subscription_charge_success",
        "payment.transfer_success",
        "payment.transfer_failed",
        "community.created",
        "subscription.activated",
    ];

    for routing_key in events_to_bind {
        let _ = state
            .amqp_channel
            .queue_bind(
                queue_name,
                "app.events",
                routing_key,
                QueueBindOptions::default(),
                FieldTable::default(),
            )
            .await;
    }

    let mut consumer = state
        .amqp_channel
        .basic_consume(
            queue_name,
            "wallet_service_consumer",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await
        .expect("Failed to create consumer");

    tracing::info!("Started wallet-service consumer");

    tokio::spawn(async move {
        while let Some(delivery_result) = consumer.next().await {
            match delivery_result {
                Ok(delivery) => {
                    if let Ok(event) = serde_json::from_slice::<AppEvent>(&delivery.data) {
                        if let Err(e) = handle_event(&state, event).await {
                            tracing::error!("Error handling event: {:?}", e);
                        }
                    } else {
                        tracing::error!("Failed to parse event data");
                    }
                    let _ = delivery.ack(BasicAckOptions::default()).await;
                }
                Err(e) => {
                    tracing::error!("Error in consumer: {:?}", e);
                }
            }
        }
    });
}

async fn handle_event(state: &Arc<AppState>, event: AppEvent) -> Result<(), anyhow::Error> {
    match event {
        AppEvent::SubscriptionChargeSuccess {
            amount,
            owner_id,
            paystack_reference,
            ..
        } => {
            // credit creator wallet
            let mut tx = state.db.begin().await?;

            // check if wallet exists
            let wallet = sqlx::query!(
                "SELECT id, currency FROM wallet.wallets WHERE owner_id = $1",
                owner_id
            )
            .fetch_optional(&mut *tx)
            .await?;

            let (wallet_id, currency) = if let Some(w) = wallet {
                (w.id, w.currency)
            } else {
                let id = cuid::cuid2();
                let currency = "NGN".to_string();
                sqlx::query!(
                    "INSERT INTO wallet.wallets (id, owner_id, currency) VALUES ($1, $2, $3)",
                    id,
                    owner_id,
                    currency
                )
                .execute(&mut *tx)
                .await?;
                (id, currency)
            };

            let reference = format!("charge_success:{}", paystack_reference);

            // check if already credited
            let exists = sqlx::query!(
                "SELECT id FROM wallet.ledger_entries WHERE reference = $1",
                reference
            )
            .fetch_optional(&mut *tx)
            .await?;

            if exists.is_none() {
                let amount_bd = BigDecimal::from_str(&amount).unwrap_or_default();
                let ledger_id = cuid::cuid2();
                sqlx::query!(
                    r#"
                    INSERT INTO wallet.ledger_entries (id, wallet_id, type, amount, currency, description, reference)
                    VALUES ($1, $2, $3, $4, $5, $6, $7)
                    "#,
                    ledger_id, wallet_id, "credit", amount_bd, currency, "Subscription payment", reference
                ).execute(&mut *tx).await?;
            }

            tx.commit().await?;
        }
        AppEvent::TransferSuccess {
            paystack_transfer_code,
            ..
        } => {
            // mark withdrawal completed
            if !paystack_transfer_code.is_empty() {
                sqlx::query!(
                    "UPDATE wallet.withdrawals SET status = 'completed', updated_at = now() WHERE paystack_transfer_code = $1",
                    paystack_transfer_code
                ).execute(&state.db).await?;
            }
        }
        AppEvent::TransferFailed {
            paystack_transfer_code,
            failure_reason,
            ..
        } => {
            // reverse debit
            if !paystack_transfer_code.is_empty() {
                let mut tx = state.db.begin().await?;

                let withdrawal = sqlx::query!(
                    "SELECT id, wallet_id, amount, currency, status FROM wallet.withdrawals WHERE paystack_transfer_code = $1",
                    paystack_transfer_code
                ).fetch_optional(&mut *tx).await?;

                if let Some(w) = withdrawal {
                    if w.status == "processing" || w.status == "pending" {
                        sqlx::query!(
                            "UPDATE wallet.withdrawals SET status = 'failed', failure_reason = $1, updated_at = now() WHERE id = $2",
                            failure_reason, w.id
                        ).execute(&mut *tx).await?;

                        let ledger_id = cuid::cuid2();
                        let reference = format!("withdrawal_failed:{}", w.id);

                        let exists = sqlx::query!(
                            "SELECT id FROM wallet.ledger_entries WHERE reference = $1",
                            reference
                        )
                        .fetch_optional(&mut *tx)
                        .await?;

                        if exists.is_none() {
                            sqlx::query!(
                                r#"
                                INSERT INTO wallet.ledger_entries (id, wallet_id, type, amount, currency, description, reference)
                                VALUES ($1, $2, $3, $4, $5, $6, $7)
                                "#,
                                ledger_id, w.wallet_id, "credit", w.amount, w.currency, "Withdrawal failed reversal", reference
                            ).execute(&mut *tx).await?;
                        }
                    }
                }

                tx.commit().await?;
            }
        }
        AppEvent::SubscriptionActivated {
            subscription_id,
            community_id,
            user_id,
            owner_id,
            amount,
            ..
        } => {
            let mut tx = state.db.begin().await?;

            let wallet = sqlx::query!(
                "SELECT id, currency FROM wallet.wallets WHERE owner_id = $1",
                owner_id
            )
            .fetch_optional(&mut *tx)
            .await?;

            let wallet_id = if let Some(w) = wallet {
                w.id
            } else {
                tracing::error!("Wallet not found for community owner {}", owner_id);
                return Ok(());
            };

            let amount_bd = BigDecimal::from_str(&amount).unwrap_or_default();
            let creator_earnings = amount_bd * BigDecimal::from_str("0.90").unwrap();

            let reference = format!("subscription:{}:earning", subscription_id);

            let exists = sqlx::query!(
                "SELECT id FROM wallet.ledger_entries WHERE reference = $1",
                reference
            )
            .fetch_optional(&mut *tx)
            .await?;

            if exists.is_none() {
                let ledger_id = cuid::cuid2();
                let description = format!("Subscription earning from community {}", community_id);
                let metadata = serde_json::json!({
                    "subscription_id": subscription_id,
                    "community_id": community_id,
                    "user_id": user_id,
                    "category": "subscription_earning"
                });

                sqlx::query!(
                    r#"
                    INSERT INTO wallet.ledger_entries (id, wallet_id, type, amount, currency, description, reference, metadata)
                    VALUES ($1, $2, $3, $4, 'NGN', $5, $6, $7)
                    "#,
                    ledger_id, wallet_id, "credit", creator_earnings, description, reference, metadata
                ).execute(&mut *tx).await?;

                tracing::info!(
                    "Credited {} to wallet {} for subscription {}",
                    creator_earnings,
                    wallet_id,
                    subscription_id
                );
            }

            tx.commit().await?;
        }
        AppEvent::CommunityCreated {
            owner_id, is_paid, ..
        } => {
            if is_paid {
                let exists = sqlx::query!(
                    "SELECT id FROM wallet.wallets WHERE owner_id = $1",
                    owner_id
                )
                .fetch_optional(&state.db)
                .await?;

                if exists.is_none() {
                    let id = cuid::cuid2();
                    sqlx::query!(
                        "INSERT INTO wallet.wallets (id, owner_id, currency) VALUES ($1, $2, 'NGN')",
                        id, owner_id
                    ).execute(&state.db).await?;
                    tracing::info!("Created wallet for user {}", owner_id);
                }
            }
        }
        _ => {}
    }
    Ok(())
}
