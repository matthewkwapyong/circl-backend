pub mod consumer;
pub mod handler;

use crate::AppState;
use crate::db;
use crate::error::NotificationError;

use cuid::cuid2;
use shared::events::AppEvent;
use std::sync::Arc;

async fn process_message(
    state: &Arc<AppState>,
    delivery_data: &Vec<u8>,
) -> Result<(), NotificationError> {
    let event: AppEvent = serde_json::from_slice(delivery_data).map_err(|e| {
        tracing::error!(error = %e, "Failed to parse event");
        NotificationError::InvalidEvent
    })?;

    let event_id = match &event {
        AppEvent::EmailVerificationRequested { event_id, .. } => event_id.clone(),
        AppEvent::PasswordResetRequested { event_id, .. } => event_id.clone(),
        AppEvent::SubscriptionActivated { event_id, .. } => event_id.clone(),
        AppEvent::SubscriptionCancelled { event_id, .. } => event_id.clone(),
        AppEvent::SubscriptionPaymentFailed { event_id, .. } => event_id.clone(),
        _ => String::new(),
    };
    if event_id.is_empty() {
        return Ok(());
    }
    let already_processed = db::get_processed_event(&state.db, &event_id).await?;
    if already_processed.is_some() {
        tracing::info!(event_id = %event_id, "Event already processed, skipping");
        return Ok(());
    }
    let result = match &event {
        AppEvent::EmailVerificationRequested { token, email, .. } => {
            handler::handle_verification_requested(&state, &email, &token).await
        }
        AppEvent::PasswordResetRequested { email, token, .. } => {
            handler::handle_password_reset_requested(&state, &email, &token).await
        }
        AppEvent::SubscriptionActivated {
            email,
            community_name,
            interval,
            current_period_end,
            ..
        } => {
            handler::handle_subscription_activated(
                &state,
                &email,
                &community_name,
                &interval,
                &current_period_end,
            )
            .await
        }
        AppEvent::SubscriptionCancelled {
            email,
            community_name,
            access_until,
            ..
        } => {
            handler::handle_subscription_cancelled(&state, &email, &community_name, &access_until)
                .await
        }
        AppEvent::SubscriptionPaymentFailed {
            email,
            community_name,
            ..
        } => handler::handle_payment_failed(&state, &email, &community_name).await,
        _ => Ok(()),
    };

    match result {
        Ok(_) => {
            let mut tx = state
                .db
                .begin()
                .await
                .map_err(|_| NotificationError::DatabaseError)?;
            sqlx::query!(
                "INSERT INTO notification.processed_events (id, event_id, event_type, processed_at)
                             VALUES ($1, $2, $3, now())",
                cuid2(),
                event_id,
                event_type_str(&event),
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to insert processed event");
                NotificationError::Internal
            })?;

            sqlx::query!(
                "INSERT INTO notification.notification_log
                          (id, event_id, recipient_email, event_type, status, sent_at)
                          VALUES ($1, $2, $3, $4, 'sent', now())",
                cuid2(),
                event_id,
                extract_email(&event),
                event_type_str(&event),
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to insert notification log");
                NotificationError::Internal
            })?;

            tx.commit().await.map_err(|e| {
                tracing::error!(error = %e, "Failed to commit processed event");
                NotificationError::Internal
            })?;
            tracing::info!(
                event_id = %event_id,
                event_type = %event_type_str(&event),
                "Notification sent successfully"
            );
            Ok(())
        }
        Err(err) => {
            tracing::error!(error = %err, "Failed to process event");
            // log failure
            sqlx::query!(
                "INSERT INTO notification.notification_log
                             (id, event_id, recipient_email, event_type, status, error, sent_at)
                             VALUES ($1, $2, $3, $4, 'failed', $5, now())",
                cuid2(),
                event_id,
                extract_email(&event),
                event_type_str(&event),
                err.to_string(),
            )
            .execute(&state.db)
            .await
            .ok(); // best effort log, don't fail on log failure

            tracing::error!(
                event_id = %event_id,
                event_type = %event_type_str(&event),
                error = %err,
                "Failed to send notification"
            );
            return Err(err);
        }
    }
}

fn event_type_str(event: &AppEvent) -> &'static str {
    match event {
        AppEvent::EmailVerificationRequested { .. } => "email.verification_requested",
        AppEvent::PasswordResetRequested { .. } => "email.password_reset_requested",
        AppEvent::SubscriptionActivated { .. } => "subscription.activated",
        AppEvent::SubscriptionCancelled { .. } => "subscription.cancelled",
        _ => ""
    }
}

fn extract_email(event: &AppEvent) -> &str {
    match event {
        AppEvent::EmailVerificationRequested { email, .. } => email,
        AppEvent::PasswordResetRequested { email, .. } => email,
        AppEvent::SubscriptionActivated { email, .. } => email,
        AppEvent::SubscriptionCancelled { email, .. } => email,
        AppEvent::SubscriptionPaymentFailed { email, .. } => email,
        _ => ""

    }
}