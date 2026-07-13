use crate::state::AppState;
use axum::{
    body::Body,
    extract::State,
    http::{Method, Request},
    middleware::Next,
    response::Response,
};
use sqlx;
use std::sync::Arc;
use std::time::Instant;

pub async fn audit_middleware(
    State(state): State<Arc<AppState>>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let user_id = req.extensions().get::<String>().cloned();
    let request_id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let ip_address = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let user_agent = req
        .headers()
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let start = Instant::now();
    let response = next.run(req).await;
    let duration_ms = start.elapsed().as_millis() as i32;
    let status_code = response.status().as_u16() as i32;

    // only audit mutating requests
    let is_mutating = matches!(
        method,
        Method::POST | Method::PATCH | Method::PUT | Method::DELETE
    );

    if is_mutating {
        let db = state.db.clone();
        tokio::spawn(async move {
            let result = sqlx::query!(
                r#"
                INSERT INTO gateway.audit_logs
                (id, request_id, user_id, method, path, status_code,
                 ip_address, user_agent, duration_ms, created_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, now())
                "#,
                cuid::cuid2(),
                request_id,
                user_id,
                method.as_str(),
                path,
                status_code,
                ip_address,
                user_agent,
                duration_ms,
            )
            .execute(&db)
            .await;

            if let Err(e) = result {
                tracing::error!(error = %e, "Failed to insert audit log");
            }
        });
    }

    response
}
