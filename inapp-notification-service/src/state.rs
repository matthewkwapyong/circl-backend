use sqlx::PgPool;
// use redis::aio::ConnectionManager;
use crate::config::Config;
use lapin::Channel;
use crate::ws::connection::Connections;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    // pub redis: ConnectionManager,
    pub connections: Connections,
    pub config: Config,
    pub amqp: Channel,
    // add this
}
