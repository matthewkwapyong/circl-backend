use axum::BoxError;
use axum::Json;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::json;
use std::sync::Arc;
use tower_governor::errors::GovernorError;
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::PeerIpKeyExtractor,
};

// pub fn login_rate_limiter_config() ->  GovernorLayer<PeerIpKeyExtractor, NoOpMiddleware<QuantaInstant>,_> {

//     let config = Arc::new(
//         GovernorConfigBuilder::default()
//             .per_second(60) // window
//             .burst_size(5) // max requests in window
//             .finish()
//             .unwrap(),
//     );

//    let b =  GovernorLayer::new(config);
//    b
// }

pub async fn handle_rate_limit_error(_: BoxError) -> impl IntoResponse {
    (
        StatusCode::TOO_MANY_REQUESTS,
        Json(serde_json::json!({
            "error": "RATE_LIMIT_EXCEEDED",
            "message": "Too many requests, please slow down"
        })),
    )
}
