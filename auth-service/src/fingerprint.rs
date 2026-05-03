use hex;
use sha2::{Digest, Sha256};
#[derive(Debug)]
pub struct DeviceInfo {
    pub fingerprint: String,
    pub user_agent: String,
    pub ip: String,
}

pub fn extract_device_info(headers: axum::http::HeaderMap, trust_proxy: bool) -> DeviceInfo {
    let user_agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .to_string();

    let accept_language = headers
        .get("accept-language")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown");

    let ip = if trust_proxy {
        headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .unwrap_or("unknown")
            .trim()
            .to_string()
    } else {
        "unknown".to_string() // raw IP comes from ConnectInfo
    };

    let fingerprint = generate_fingerprint(&user_agent, &ip, accept_language);

    DeviceInfo {
        fingerprint,
        user_agent,
        ip,
    }
}

pub fn generate_fingerprint(user_agent: &str, ip: &str, accept_language: &str) -> String {
    let raw = format!("{}|{}|{}", user_agent, ip, accept_language);
    let hash = Sha256::digest(raw.as_bytes());
    hex::encode(hash)
}
