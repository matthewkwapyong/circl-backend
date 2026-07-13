use crate::error::GatewayError;
use crate::proxy::client::{forward_request, resolve_target_url};
use crate::state::AppState;
use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;
use std::sync::Arc;

pub async fn proxy_handler(
    State(state): State<Arc<AppState>>,
    req: Request<Body>,
) -> Result<Response, GatewayError> {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(|q| q.to_string());
    let headers = req.headers().clone();

    // extract user_id injected by auth middleware
    let user_id = req.extensions().get::<String>().cloned();

    // extract request_id injected by request_id middleware
    let request_id = headers
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    // extract real IP
    let real_ip = if state.config.trust_proxy {
        headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
    } else {
        None
    };

    // resolve target service URL
    let target_url =
        resolve_target_url(&path, query.as_deref(), &state.config).ok_or_else(|| {
            tracing::warn!(path = %path, "No service found for path");
            GatewayError::NotFound
        })?;
    // read body
    let body = to_bytes(req.into_body(), usize::MAX)
        .await
        .map_err(|_| GatewayError::Internal)?;

    // forward request
    let response = forward_request(
        &state.http_client,
        &target_url,
        method,
        headers,
        body,
        user_id.as_deref(),
        &state.config.internal_secret,
        &request_id,
        // real_ip.as_deref(),
    )
    .await?;

    // build axum response from reqwest response
    let status = StatusCode::from_u16(response.status().as_u16())
        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

    let mut builder = Response::builder().status(status);

    // forward response headers
    for (name, value) in response.headers().iter() {
        builder = builder.header(name, value);
    }

    // stream response body
    let body = response
        .bytes()
        .await
        .map_err(|_| GatewayError::BadGateway)?;

    Ok(builder
        .body(Body::from(body))
        .map_err(|_| GatewayError::Internal)?)
}

pub async fn health_handler() -> impl IntoResponse {
    axum::Json(serde_json::json!({
        "status": "ok",
        "service": "api-gateway",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

pub async fn health_services_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let services = [
        ("auth", &state.config.auth_service_url),
        ("user", &state.config.auth_service_url),
        ("community", &state.config.community_service_url),
        ("subscription", &state.config.subscription_service_url),
        ("inapp", &state.config.inapp_service_url),
        ("wallet", &state.config.wallet_service_url),
    ];

    let mut results = serde_json::Map::new();
    results.insert("gateway".to_string(), serde_json::json!("ok"));

    let checks = services.iter().map(|(name, url)| {
        let client = state.http_client.clone();
        let url = format!("{}/health", url);
        let name = name.to_string();
        async move {
            let status = client
                .get(&url)
                .timeout(std::time::Duration::from_secs(3))
                .send()
                .await
                .map(|r| {
                    if r.status().is_success() {
                        "ok"
                    } else {
                        "degraded"
                    }
                })
                .unwrap_or("unreachable");
            (name, status)
        }
    });

    let results_vec = futures_util::future::join_all(checks).await;
    let mut all_ok = true;

    for (name, status) in results_vec {
        if status != "ok" {
            all_ok = false;
        }
        results.insert(name, serde_json::json!(status));
    }

    let status_code = if all_ok {
        StatusCode::OK
    } else {
        StatusCode::MULTI_STATUS
    };

    (status_code, axum::Json(serde_json::Value::Object(results)))
}
