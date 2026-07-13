#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    // pub redis_url: String,
    pub trust_proxy: bool,
    pub internal_secret: String,
    pub rabbitmq_url: String,
    pub frontend_url: String,
    pub auth_service_url: String,
    pub community_service_url: String,
    pub env: String, // "development" | "production"
    pub paystack_public_key: String,
    pub paystack_secret_key: String,
    pub paystack_url: String,
    pub otlp_endpoint: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: std::env::var("DATABASE_URL").expect("DATABASE_URL missing"),
            // redis_url: std::env::var("REDIS_URL").expect("REDIS_URL missing"),
            trust_proxy: std::env::var("TRUST_PROXY")
                .unwrap_or_else(|_| "false".to_string())
                .parse()
                .unwrap_or(false),
            internal_secret: std::env::var("INTERNAL_SECRET").expect("INTERNAL_SECRET missing"),
            frontend_url: std::env::var("FRONTEND_URL").expect("FRONTEND_URL missing"),
            paystack_public_key: std::env::var("PAYSTACK_PUBLIC_KEY").expect("PAYSTACK_PUBLIC_KEY missing"),
            paystack_secret_key: std::env::var("PAYSTACK_SECRET_KEY").expect("PAYSTACK_SECRET_KEY missing"),
            paystack_url: std::env::var("PAYSTACK_URL").expect("PAYSTACK_URL missing"),
            auth_service_url: std::env::var("AUTH_SERVICE_URL").expect("AUTH_SERVICE_URL missing"),
            community_service_url: std::env::var("COMMUNITY_SERVICE_URL").expect("COMMUNITY_SERVICE_URL missing"),
            rabbitmq_url: std::env::var("RABBITMQ_URL").expect("RABBITMQ_URL missing"),
            env: std::env::var("APP_ENV").unwrap_or_else(|_| "development".to_string()),
            otlp_endpoint: std::env::var("OTLP_ENDPOINT")
                .unwrap_or_else(|_| "http://localhost:4317".to_string()),
        }
    }
}
