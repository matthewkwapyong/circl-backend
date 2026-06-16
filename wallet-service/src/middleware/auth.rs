use std::sync::Arc;

use crate::{WalletError, jwt::Claims};
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use reqwest::StatusCode;

use crate::{jwt, state::AppState};

pub async fn jwt_middleware(
    State(state): State<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> Result<Response, WalletError> {
    let token = jwt::extract_token(&request).ok_or(WalletError::Unauthorized)?;
    let client = reqwest::Client::new();
    let res = client
        .get(format!(
            "{}/auth/verify_access",
            state.config.auth_service_url
        ))
        .header("x-internal-secret", &state.config.internal_secret)
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .map_err(|_| WalletError::Internal)?;
    match res.status() {
        StatusCode::OK => {
            let claims = res.json::<Claims>().await.map_err(|error| {
                tracing::error!(error=%error);
                WalletError::Internal
            })?;

            request.extensions_mut().insert(claims);
            Ok(next.run(request).await)
        }
        StatusCode::UNAUTHORIZED => Err(WalletError::Unauthorized),
        _ => Err(WalletError::Internal),
    }
}
