use axum::extract::ConnectInfo;
use axum::http::Request;
use std::net::SocketAddr;
use tower_governor::{GovernorLayer, governor::GovernorConfig, governor::GovernorConfigBuilder};
use tower_governor::{errors::GovernorError, key_extractor::KeyExtractor};
use governor::middleware::NoOpMiddleware;
use governor::clock::QuantaInstant;

#[derive(Clone)]
pub struct SmartIpExtractor {
    pub trust_proxy: bool,
}

impl KeyExtractor for SmartIpExtractor {
    type Key = String;

    fn extract<B>(&self, req: &Request<B>) -> Result<Self::Key, GovernorError> {
        if self.trust_proxy {
            // read real IP from X-Forwarded-For
            let forwarded = req
                .headers()
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(',').next())
                .map(|s| s.trim().to_string());

            forwarded.ok_or(GovernorError::UnableToExtractKey)
        } else {
            // use raw connection IP
            req.extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|addr| addr.0.ip().to_string())
                .ok_or(GovernorError::UnableToExtractKey)
        }
    }
}

// ── Rate limiter configs ─────────────────────────────────────────
 // GovernorConfig<SmartIpExtractor, NoOpMiddleware<QuantaInstant>>
 //
// standard limit — all non-auth routes
// 60 requests per minute burst of 30
pub fn standard_rate_limiter(trust_proxy: bool) ->  GovernorConfig<SmartIpExtractor, NoOpMiddleware<QuantaInstant>>
 {
    GovernorConfigBuilder::default()
        .per_second(60)
        .burst_size(30)
        .key_extractor(SmartIpExtractor { trust_proxy })
        .finish()
        .unwrap()
}

// strict limit — auth routes
// 10 requests per minute burst of 5
pub fn auth_rate_limiter(trust_proxy: bool) -> GovernorConfig<SmartIpExtractor, NoOpMiddleware<QuantaInstant>>
 {
    GovernorConfigBuilder::default()
        .per_second(60)
        .burst_size(5)
        .key_extractor(SmartIpExtractor { trust_proxy })
        .finish()
        .unwrap()
}
