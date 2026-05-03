use crate::{AppState, error::NotificationError, templates};
use lettre::message::{Mailbox, header::ContentType};
use lettre::{AsyncTransport, Message};

pub async fn handle_verification_requested(
    state: &AppState,
    email: &str,
    token: &str,
) -> Result<(), NotificationError> {
    let link = format!("{}/verify?token={}", state.config.frontend_url, token);
    let (subject, html) = templates::email_verification::verification_email(&link);

    let email = message_builder(email, subject, html);

    // let  g = state.mailer.send(email).await;
    state.mailer.send(email).await.map_err(|e| {
        tracing::error!(error = %e, "Failed to send password reset email");
        NotificationError::Internal
    })?;

    Ok(())
}
pub async fn handle_password_reset_requested(
    state: &AppState,
    email: &str,
    token: &str,
) -> Result<(), NotificationError> {
    let link = format!(
        "{}/password-reset?token={}",
        state.config.frontend_url, token
    );
    let (subject, html) = templates::password_reset::password_reset_template(&link);

    let email = message_builder(email, subject, html);
    
    state.mailer.send(email).await.map_err(|e| {
        tracing::error!(error = %e, "Failed to send password reset email");
        NotificationError::Internal
    })?;

    Ok(())
}
pub async fn handle_subscription_activated(
    state: &AppState,
    email: &str,
    community_name: &str,
    interval: &str,
    current_period_end: &str,
) -> Result<(), NotificationError> {
    let (subject, html) =
        templates::subscription_activated::subscription_activated_template(&community_name,interval,current_period_end);

    let email = message_builder(email, subject, html);

    state.mailer.send(email).await.map_err(|e| {
        tracing::error!(error = %e, "Failed to send subscription activated email");
        NotificationError::Internal
    })?;

    Ok(())
}
pub async fn handle_subscription_cancelled(
    state: &AppState,
    email: &str,
    community_name: &str,
    access_until: &str,
) -> Result<(), NotificationError> {
    let (subject, html) =
        templates::subscription_cancelled::subscription_cancelled_template(&community_name,access_until);

    let email = message_builder(email, subject, html);
    
    state.mailer.send(email).await.map_err(|e| {
        tracing::error!(error = %e, "Failed to send subscription cancelled email");
        NotificationError::Internal
    })?;

    Ok(())
}

pub async fn handle_payment_failed(
    state: &AppState,
    email: &str,
    community_name: &str,
) -> Result<(), NotificationError> {
    let (subject, html) =
        templates::payment_failed::payment_failed_template(&community_name);

    let email = message_builder(email, subject, html);
    state.mailer.send(email).await.map_err(|e| {
        tracing::error!(error = %e, "Failed to send subscription payment failed email");
        NotificationError::Internal
    })?;

    Ok(())
}

fn message_builder(to: &str, subject:String, body: String) -> Message {
    Message::builder()
        .from("vendoor7@gmail.com".parse().unwrap())
        .to(Mailbox::new(Some("client".to_owned()), to.parse().unwrap()))
        .subject(subject)
        .header(ContentType::TEXT_HTML)
        .body(body.to_string())
        .unwrap()
}
