use sqlx::PgPool;
// use redis::aio::ConnectionManager;
use crate::config::Config;
use lapin::Channel;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    // pub redis: ConnectionManager,
    pub config: Config,
    pub amqp: Channel, // add this
    pub s3: aws_sdk_s3::Client,
}
