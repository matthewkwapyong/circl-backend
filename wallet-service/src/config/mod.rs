#[derive(Clone,Debug)]
pub struct Config {
    pub database_url: String,
    // pub redis_url: String,
    pub trust_proxy: bool,
    pub internal_secret: String,
    pub rabbitmq_url: String,
    pub frontend_url: String,
    pub auth_service_url: String,
    pub smtp_url: String,
    pub smtp_username: String,
    pub smtp_password: String,
    pub env: String, // "development" | "production"
    pub r2_access_key_id: String,
    pub r2_secret_access_key: String,
    pub r2_url: String,
    pub r2_public_url: String,
    pub paystack_secret_key: String,
    pub paystack_url: String,
    pub otlp_endpoint: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: std::env::var("DATABASE_URL").expect("DATABASE_URL missing"),
            // redis_url: std::env::var("REDIS_URL").expect("REDIS_URL missing"),
            smtp_url: std::env::var("SMTP_URL").expect("SMTP_URL missing"),
            smtp_username: std::env::var("SMTP_USERNAME").expect("SMTP_USERNAME missing"),
            smtp_password: std::env::var("SMTP_PASSWORD").expect("SMTP_PASSWORD missing"),
            r2_access_key_id: std::env::var("R2_ACCESS_KEY_ID").expect("R2_ACCESS_KEY_ID missing"),
            r2_secret_access_key: std::env::var("R2_SECRET_ACCESS_KEY")
                .expect("R2_SECRET_ACCESS_KEY missing"),
            r2_url: std::env::var("R2_URL").expect("R2_URL missing"),
            r2_public_url: std::env::var("R2_PUBLIC_URL").expect("R2_PUBLIC_URL missing"),
            paystack_secret_key: std::env::var("PAYSTACK_SECRET_KEY").expect("PAYSTACK_SECRET_KEY missing"),
            paystack_url: std::env::var("PAYSTACK_URL").unwrap_or_else(|_| "https://api.paystack.co".to_string()),
            trust_proxy: std::env::var("TRUST_PROXY")
                .unwrap_or_else(|_| "false".to_string())
                .parse()
                .unwrap_or(false),
            internal_secret: std::env::var("INTERNAL_SECRET").expect("INTERNAL_SECRET missing"),
            frontend_url: std::env::var("FRONTEND_URL").expect("FRONTEND_URL missing"),
            auth_service_url: std::env::var("AUTH_SERVICE_URL").expect("AUTH_SERVICE_URL missing"),
            rabbitmq_url: std::env::var("RABBITMQ_URL").expect("RABBITMQ_URL missing"),
            env: std::env::var("APP_ENV").unwrap_or_else(|_| "development".to_string()),
            otlp_endpoint: std::env::var("OTLP_ENDPOINT")
                .unwrap_or_else(|_| "http://localhost:4317".to_string()),
        }
    }
}
