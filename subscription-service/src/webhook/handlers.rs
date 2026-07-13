use crate::AppState;
use crate::error::SubscriptionError;
use crate::model;
use crate::shared as subscription_shared;
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use cuid;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha512;
use std::sync::Arc;

type HmacSha512 = Hmac<Sha512>;

pub async fn handle_paystack_webhook(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, SubscriptionError> {
    let signature = headers
        .get("x-paystack-signature")
        .and_then(|val| val.to_str().ok())
        .unwrap_or_default();

    let mut mac = HmacSha512::new_from_slice(state.config.paystack_secret_key.as_bytes())
        .map_err(|_| SubscriptionError::Internal)?;

    mac.update(&body);
    let result = mac.finalize().into_bytes();
    let expected_signature = hex::encode(result);

    if signature != expected_signature {
        tracing::error!("Invalid Paystack webhook signature");
        return Err(SubscriptionError::InvalidValue);
    }

    let event: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => {
            tracing::error!(error=%e, "Failed to parse webhook JSON");
            return Err(SubscriptionError::InvalidValue);
        }
    };
    let event_type = event["event"].as_str().unwrap_or_default();
    let reference = event["data"]["reference"].as_str().unwrap_or_default();

    let idempotency_key = match event_type {
        "subscription.create" => {
            let code = event["data"]["subscription_code"]
                .as_str()
                .unwrap_or_default();
            if code.is_empty() {
                "".to_string()
            } else {
                format!("sub_create:{}", code)
            }
        }
        "subscription.disable" => {
            let code = event["data"]["subscription_code"]
                .as_str()
                .unwrap_or_default();
            if code.is_empty() {
                "".to_string()
            } else {
                format!("sub_disable:{}", code)
            }
        }
        "invoice.payment_failed" => {
            let code = event["data"]["subscription"]["subscription_code"]
                .as_str()
                .unwrap_or_default();
            let invoice_code = event["data"]["invoice_code"].as_str().unwrap_or_default();
            if invoice_code.is_empty() {
                "".to_string()
            } else {
                format!("payment_failed:{}:{}", code, invoice_code)
            }
        }
        _ => {
            if reference.is_empty() {
                "".to_string()
            } else {
                reference.to_string()
            }
        }
    };

    if !idempotency_key.is_empty() {
        let processed = sqlx::query!(
            "SELECT paystack_reference FROM subscription.processed_webhook_events WHERE paystack_reference = $1",
            idempotency_key
        )
        .fetch_optional(&state.db)
        .await
        .unwrap_or(None);

        if processed.is_some() {
            tracing::info!("Webhook event {} already processed", idempotency_key);
            return Ok(StatusCode::OK);
        }
    }

    match event_type {
        "charge.success" => handle_charge_success(&state, &event).await?,
        "transfer.success" => handle_transfer_success(&state, &event).await?,
        "transfer.failed" => handle_transfer_failed(&state, &event).await?,
        "subscription.create" => handle_subscription_create(&state, &event).await?,
        "subscription.disable" => handle_subscription_disable(&state, &event).await?,
        "invoice.payment_failed" => handle_invoice_payment_failed(&state, &event).await?,
        "invoice.update" => handle_invoice_update(&state, &event).await?,
        _ => {
            tracing::info!("Unhandled Paystack event: {}", event_type);
        }
    }

    if !idempotency_key.is_empty() {
        let _ = sqlx::query!(
            "INSERT INTO subscription.processed_webhook_events (paystack_reference) VALUES ($1)",
            idempotency_key
        )
        .execute(&state.db)
        .await;
    }

    Ok(StatusCode::OK)
}

async fn handle_charge_success(
    state: &Arc<AppState>,
    event: &Value,
) -> Result<(), SubscriptionError> {
    let customer_code = event["data"]["customer"]["customer_code"]
        .as_str()
        .unwrap_or_default();
    let reference = event["data"]["reference"].as_str().unwrap_or_default();
    let amount = event["data"]["amount"].as_f64().unwrap_or(0.0) / 100.0;

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| SubscriptionError::Internal)?;

    let community_id = event["data"]["metadata"]["community_id"]
        .as_str()
        .unwrap_or_default();

    let sub = sqlx::query_as!(
        crate::subscription::model::Subscription,
        "SELECT * FROM subscription.subscriptions WHERE paystack_customer_code = $1 AND community_id = $2 AND status = 'pending'",
        customer_code,
        community_id
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| SubscriptionError::Internal)?;

    let sub = match sub {
        Some(s) => s,
        None => {
            let existing = sqlx::query_as!(
                crate::subscription::model::Subscription,
                "SELECT * FROM subscription.subscriptions WHERE paystack_customer_code = $1 AND community_id = $2",
                customer_code,
                community_id
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| SubscriptionError::Internal)?;

            if let Some(s) = existing {
                s
            } else {
                tracing::warn!(
                    "No subscription found for charge.success. customer: {}, community: {}",
                    customer_code,
                    community_id
                );
                return Ok(());
            }
        }
    };

    let now = chrono::Utc::now().naive_utc();
    // let next_month = now + chrono::Months::new(1);

    let current_period_start = now;
    // let current_period_end = next_month;
    let current_period_end = match sub.interval.as_str() {
        "year" => now + chrono::Months::new(12),
        _ => now + chrono::Months::new(1),
    };

    sqlx::query!(
        r#"
        UPDATE subscription.subscriptions
        SET status = 'active', current_period_start = $1, current_period_end = $2, updated_at = now()
        WHERE id = $3
        "#,
        current_period_start,
        current_period_end,
        sub.id
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| SubscriptionError::Internal)?;
    sqlx::query!(
        r#"
        UPDATE subscription.invoices
        SET status = 'paid', paid_at = now()
        WHERE paystack_reference = $1
        "#,
        reference
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| SubscriptionError::Internal)?;

    // sqlx::query!(
    //     r#"
    //     INSERT INTO subscription.invoices (id, subscription_id, amount, status, paystack_reference, paid_at)
    //     VALUES ($1, $2, $3, 'paid', $4, $5)
    //     "#,
    //     cuid::cuid2(),
    //     sub.id,
    //     bigdecimal::BigDecimal::from_f64(amount).unwrap_or_default(),
    //     reference,
    //     now
    // )
    // .execute(&mut *tx)
    // .await
    // .map_err(|_| SubscriptionError::Internal)?;

    sqlx::query!(
        r#"
        INSERT INTO subscription.member_access (user_id, community_id, has_access, expires_at)
        VALUES ($1, $2, true, $3)
        ON CONFLICT (user_id, community_id) DO UPDATE
        SET has_access = true, expires_at = EXCLUDED.expires_at, updated_at = now()
        "#,
        sub.user_id,
        sub.community_id,
        current_period_end
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| SubscriptionError::Internal)?;

    tx.commit().await.map_err(|_| SubscriptionError::Internal)?;

    let user_email = event["data"]["customer"]["email"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    let client = reqwest::Client::new();

    let community = subscription_shared::get_community(
        &client,
        &state.config.community_service_url,
        &state.config.internal_secret,
        &sub.community_id,
    )
    .await;
    let Ok(community) = community else {
        tracing::error!(
            "Failed to fetch community data, {:?} \n reference:{}",
            &sub,
            reference
        );
        return Err(SubscriptionError::Internal);
    };

    let app_event = shared::events::AppEvent::SubscriptionActivated {
        event_id: cuid::cuid2(),
        user_id: sub.user_id.clone(),
        email: user_email,
        community_name: community.name.clone(),
        community_id: sub.community_id.clone(),
        owner_id: community.owner_id.clone(),
        subscription_id: sub.id.clone(),
        amount: amount.to_string(),
        interval: sub.interval.clone(),
        current_period_end: current_period_end.to_string(),
    };
    let _ = state
        .amqp
        .basic_publish(
            "app.events",
            "subscription.activated",
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&app_event).unwrap().as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2),
        )
        .await;
    // let event = shared::events::AppEvent::SubscriptionChargeSuccess {
    //     event_id: cuid::cuid2(),
    //     subscription_id: sub.id.clone(),
    //     community_id: sub.community_id.clone(),
    //     owner_id: community.owner_id.clone(),
    //     user_id: sub.user_id.clone(),
    //     amount: amount.to_string(),
    //     currency: "NGN".to_string(),
    //     paystack_reference: reference.to_string(),
    // };
    // let _ = state
    //     .amqp
    //     .basic_publish(
    //         "app.events",
    //         "payment.subscription_charge_success",
    //         lapin::options::BasicPublishOptions::default(),
    //         serde_json::to_vec(&event).unwrap().as_ref(),
    //         lapin::BasicProperties::default()
    //             .with_content_type("application/json".into())
    //             .with_delivery_mode(2),
    //     )
    //     .await;

    Ok(())
}

async fn handle_subscription_create(
    state: &Arc<AppState>,
    event: &Value,
) -> Result<(), SubscriptionError> {
    let customer_code = event["data"]["customer"]["customer_code"]
        .as_str()
        .unwrap_or_default();
    let sub_code = event["data"]["subscription_code"]
        .as_str()
        .unwrap_or_default();
    let email_token = event["data"]["email_token"].as_str().unwrap_or_default();

    sqlx::query!(
        r#"
        UPDATE subscription.subscriptions
        SET paystack_subscription_code = $1, paystack_email_token = $2
        WHERE id = (
            SELECT id FROM subscription.subscriptions
            WHERE paystack_customer_code = $3 AND status = 'pending'
            ORDER BY created_at DESC LIMIT 1
        )
        "#,
        sub_code,
        email_token,
        customer_code
    )
    .execute(&state.db)
    .await
    .map_err(|_| SubscriptionError::Internal)?;

    Ok(())
}

async fn handle_subscription_disable(
    state: &Arc<AppState>,
    event: &Value,
) -> Result<(), SubscriptionError> {
    let sub_code = event["data"]["subscription_code"]
        .as_str()
        .unwrap_or_default();

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| SubscriptionError::Internal)?;

    let sub = sqlx::query!(
        "SELECT * FROM subscription.subscriptions WHERE paystack_subscription_code = $1",
        sub_code
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| SubscriptionError::Internal)?;

    if let Some(sub) = sub {
        sqlx::query!(
            "UPDATE subscription.subscriptions SET status = 'cancelled', cancelled_at = now() WHERE id = $1",
            sub.id
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| SubscriptionError::Internal)?;

        sqlx::query!(
            "UPDATE subscription.member_access SET has_access = false WHERE user_id = $1 AND community_id = $2",
            sub.user_id,
            sub.community_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| SubscriptionError::Internal)?;

        tx.commit().await.map_err(|_| SubscriptionError::Internal)?;

        let client = reqwest::Client::new();
        let community = subscription_shared::get_community(
            &client,
            &state.config.community_service_url,
            &state.config.internal_secret,
            &sub.community_id,
        )
        .await
        .map_err(|_| SubscriptionError::Internal)?;

        let user_email = event["data"]["customer"]["email"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let app_event = shared::events::AppEvent::SubscriptionCancelled {
            event_id: cuid::cuid2(),
            user_id: sub.user_id.clone(),
            email: user_email,
            community_id: sub.community_id.clone(),
            community_name: community.name.clone(),
            access_until: sub
                .current_period_end
                .map(|d| d.to_string())
                .unwrap_or_default(),
        };

        let _ = state
            .amqp
            .basic_publish(
                "app.events",
                "subscription.cancelled",
                lapin::options::BasicPublishOptions::default(),
                serde_json::to_vec(&app_event).unwrap().as_ref(),
                lapin::BasicProperties::default()
                    .with_content_type("application/json".into())
                    .with_delivery_mode(2),
            )
            .await;
    }

    Ok(())
}

async fn handle_invoice_payment_failed(
    state: &Arc<AppState>,
    event: &Value,
) -> Result<(), SubscriptionError> {
    let sub_code = event["data"]["subscription"]["subscription_code"]
        .as_str()
        .unwrap_or_default();

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| SubscriptionError::Internal)?;

    let sub = sqlx::query!(
        "SELECT * FROM subscription.subscriptions WHERE paystack_subscription_code = $1",
        sub_code
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| SubscriptionError::Internal)?;

    if let Some(sub) = sub {
        sqlx::query!(
            "UPDATE subscription.subscriptions SET status = 'past_due' WHERE id = $1",
            sub.id
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| SubscriptionError::Internal)?;

        sqlx::query!(
            "UPDATE subscription.member_access SET has_access = false
             WHERE user_id = $1 AND community_id = $2",
            sub.user_id,
            sub.community_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| SubscriptionError::Internal)?;

        tx.commit().await.map_err(|_| SubscriptionError::Internal)?;
        let client = reqwest::Client::new();
        let community = subscription_shared::get_community(
            &client,
            &state.config.community_service_url,
            &state.config.internal_secret,
            &sub.community_id,
        )
        .await
        .map_err(|_| SubscriptionError::Internal)?;

        let user_email = event["data"]["customer"]["email"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let app_event = shared::events::AppEvent::SubscriptionPaymentFailed {
            event_id: cuid::cuid2(),
            user_id: sub.user_id.clone(),
            email: user_email,
            community_id: sub.community_id.clone(),
            community_name: community.name.clone(),
        };

        let _ = state
            .amqp
            .basic_publish(
                "app.events",
                "subscription.payment_failed",
                lapin::options::BasicPublishOptions::default(),
                serde_json::to_vec(&app_event).unwrap().as_ref(),
                lapin::BasicProperties::default()
                    .with_content_type("application/json".into())
                    .with_delivery_mode(2),
            )
            .await;
    }

    Ok(())
}

async fn handle_invoice_update(
    _state: &Arc<AppState>,
    _event: &Value,
) -> Result<(), SubscriptionError> {
    Ok(())
}

async fn handle_transfer_success(
    state: &Arc<AppState>,
    event: &Value,
) -> Result<(), SubscriptionError> {
    let transfer_code = event["data"]["transfer_code"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    let app_event = shared::events::AppEvent::TransferSuccess {
        event_id: cuid::cuid2(),
        withdrawal_id: "".to_string(),
        wallet_id: "".to_string(),
        paystack_transfer_code: transfer_code,
    };

    let _ = state
        .amqp
        .basic_publish(
            "app.events",
            "payment.transfer_success",
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&app_event).unwrap().as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2),
        )
        .await;

    Ok(())
}

async fn handle_transfer_failed(
    state: &Arc<AppState>,
    event: &Value,
) -> Result<(), SubscriptionError> {
    let transfer_code = event["data"]["transfer_code"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let reason = event["data"]["reason"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    let app_event = shared::events::AppEvent::TransferFailed {
        event_id: cuid::cuid2(),
        withdrawal_id: "".to_string(),
        wallet_id: "".to_string(),
        paystack_transfer_code: transfer_code,
        failure_reason: reason,
    };

    let _ = state
        .amqp
        .basic_publish(
            "app.events",
            "payment.transfer_failed",
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&app_event).unwrap().as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2),
        )
        .await;

    Ok(())
}
