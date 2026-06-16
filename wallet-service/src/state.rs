use crate::config::Config;
use lapin::Channel;
use sqlx::PgPool;

pub struct AppState {
    pub db: PgPool,
    pub config: Config,
    pub amqp_channel: Channel,
    pub http_client: reqwest::Client,
}
