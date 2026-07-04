use std::sync::Arc;

use crate::{error::GatewayError, state::AppState};
use axum::{
    body::Body,
    http::{
   	Request,Response
    },
    extract::State,
    http::{HeaderName, HeaderValue},
    middleware::Next,
};
use cuid::cuid2;
#[derive(Clone)]
pub struct RequestId(pub String);

pub async fn request_id_middleware(
    State(_): State<Arc<AppState>>,
    mut request: Request<Body>,
    next: Next,
) -> Result<Response<Body>, GatewayError> {
    let request_id = cuid2();

    request
        .extensions_mut()
        .insert(RequestId(request_id.clone()));
    let mut res = next.run(request).await;

    res.headers_mut().insert(
        HeaderName::from_static("x-request-id"),
        HeaderValue::from_str(&request_id).unwrap(),
    );
    Ok(res)
}
