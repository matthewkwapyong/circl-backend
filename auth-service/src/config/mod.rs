#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    // pub redis_url: String,
    pub jwt_access_secret: String,
    pub jwt_refresh_secret: String,
    // pub jwt_access_expiry_secs: u64,
    // pub jwt_refresh_expiry_days: u64,
    pub google_client_id: String,
    pub google_client_secret: String,
    pub google_redirect_url: String,
    pub trust_proxy: bool,
    pub internal_secret: String,
    pub rabbitmq_url: String,
    pub env: String, // "development" | "production"
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: std::env::var("DATABASE_URL").expect("DATABASE_URL missing"),
            // redis_url: std::env::var("REDIS_URL").expect("REDIS_URL missing"),
            jwt_access_secret: std::env::var("JWT_SECRET").expect("JWT_ACCESS_SECRET missing"),
            jwt_refresh_secret: std::env::var("JWT_REFRESH_SECRET")
                .expect("JWT_REFRESH_SECRET missing"),
            google_client_id: std::env::var("GOOGLE_CLIENT_ID").expect("GOOGLE_CLIENT_ID missing"),
            google_client_secret: std::env::var("GOOGLE_CLIENT_SECRET")
                .expect("GOOGLE_CLIENT_SECRET missing"),
            google_redirect_url: std::env::var("GOOGLE_REDIRECT_URL")
                .expect("GOOGLE_REDIRECT_URL missing"),
            trust_proxy: std::env::var("TRUST_PROXY")
                .unwrap_or_else(|_| "false".to_string())
            .parse()
                .unwrap_or(false),
            internal_secret: std::env::var("INTERNAL_SECRET").expect("INTERNAL_SECRET missing"),
            rabbitmq_url: std::env::var("RABBITMQ_URL").expect("RABBITMQ_URL missing"),
            env: std::env::var("APP_ENV").unwrap_or_else(|_| "development".to_string()),
        }
    }
}
