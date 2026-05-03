use sqlx::PgPool;
// use redis::aio::ConnectionManager;
use crate::config::Config;
use lapin::Channel;
use aws_sdk_s3 as s3;
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    // pub redis: ConnectionManager,
    pub s3: s3::Client,
    pub config: Config,
    pub amqp: Channel,
    // add this
}
