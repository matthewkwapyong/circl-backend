#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub jwt_access_secret: String,
    pub internal_secret: String,
    pub frontend_url: String,

    pub auth_service_url: String,
    pub community_service_url: String,
    pub subscription_service_url: String,
    pub inapp_service_url: String,
    pub wallet_service_url: String,

    pub port: u16,

    pub trust_proxy: bool,
    pub rate_limit_per_second: u32,
    pub rate_limit_burst: u32,
    pub otlp_endpoint: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: std::env::var("DATABASE_URL").expect("DATABASE_URL missing"),

            jwt_access_secret: std::env::var("JWT_SECRET").expect("JWT_SECRET missing"),

            internal_secret: std::env::var("INTERNAL_SECRET").expect("INTERNAL_SECRET missing"),
            frontend_url: std::env::var("FRONTEND_URL").expect("INTERNAL_SECRET missing"),

            auth_service_url: std::env::var("AUTH_SERVICE_URL").expect("AUTH_SERVICE_URL missing"),

            community_service_url: std::env::var("COMMUNITY_SERVICE_URL")
                .expect("COMMUNITY_SERVICE_URL missing"),

            subscription_service_url: std::env::var("SUBSCRIPTION_SERVICE_URL")
                .expect("SUBSCRIPTION_SERVICE_URL missing"),

            inapp_service_url: std::env::var("INAPP_SERVICE_URL")
                .expect("INAPP_SERVICE_URL missing"),

            wallet_service_url: std::env::var("WALLET_SERVICE_URL")
                .expect("WALLET_SERVICE_URL missing"),

            port: std::env::var("PORT")
                .unwrap_or_else(|_| "3000".to_string())
                .parse()
                .expect("PORT must be a valid u16"),

            trust_proxy: std::env::var("TRUST_PROXY")
                .unwrap_or_else(|_| "false".to_string())
                .parse()
                .unwrap_or(false),

            rate_limit_per_second: std::env::var("RATE_LIMIT_PER_SECOND")
                .unwrap_or_else(|_| "60".to_string())
                .parse()
                .expect("RATE_LIMIT_PER_SECOND must be a valid u32"),

            rate_limit_burst: std::env::var("RATE_LIMIT_BURST")
                .unwrap_or_else(|_| "30".to_string())
                .parse()
                .expect("RATE_LIMIT_BURST must be a valid u32"),

            otlp_endpoint: std::env::var("OTLP_ENDPOINT")
                .unwrap_or_else(|_| "http://localhost:4317".to_string()),
        }
    }
}
