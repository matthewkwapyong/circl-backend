// proxy/client.rs
use crate::error::GatewayError;
use axum::body::Bytes;
use reqwest::{Method, Response, header::HeaderMap};

pub async fn forward_request(
    client: &reqwest::Client,
    target_url: &str,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
    user_id: Option<&str>,
    internal_secret: &str,
    request_id: &str,
) -> Result<Response, GatewayError> {
    let mut req = client
        .request(method, target_url)
        .headers(headers)
        .body(body)
        .header("x-internal-secret", internal_secret)
        .header("x-request-id", request_id);

    // inject user_id if authenticated
    if let Some(uid) = user_id {
        req = req.header("x-user-id", uid);
    }

    let mut carrier = std::collections::HashMap::new();
    opentelemetry::global::get_text_map_propagator(|propagator| {
        propagator.inject(&mut carrier);
    });

    for (key, value) in carrier {
        if let (Ok(header_name), Ok(header_value)) = (
            reqwest::header::HeaderName::from_bytes(key.as_bytes()),
            reqwest::header::HeaderValue::from_str(&value),
        ) {
            req = req.header(header_name, header_value);
        }
    }

    let response = req.send().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to forward request");
        GatewayError::ServiceUnavailable
    })?;

    Ok(response)
}

pub fn resolve_target_url(
    path: &str,
    query: Option<&str>,
    config: &crate::config::Config,
) -> Option<String> {
    let service_url = if path.starts_with("/auth") {
        Some(&config.auth_service_url)
    } else if path.starts_with("/community") {
        Some(&config.community_service_url)
    } else if path.starts_with("/subscription") {
        Some(&config.subscription_service_url)
    } else if path.starts_with("/notifications") || path.starts_with("/ws-token") {
        Some(&config.inapp_service_url)
    } else if path.starts_with("/wallet") {
        Some(&config.wallet_service_url)
    } else if path.starts_with("/webhooks") {
        Some(&config.subscription_service_url)
    } else if path.starts_with("/user") {
        Some(&config.auth_service_url)
    } else if path.starts_with("/plan") {
        Some(&config.subscription_service_url)
    } else {
        None
    }?;

    let url = match query {
        Some(q) => format!("{}{}?{}", service_url, path, q),
        None => format!("{}{}", service_url, path),
    };

    Some(url)
}
