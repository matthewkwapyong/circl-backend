use sqlx::PgPool;
use crate::config::Config;
use lapin::Channel;
// use redis::aio::ConnectionManager;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    // pub redis: ConnectionManager,
    pub config: Config,
    pub amqp: Channel,
    // add this
}
