pub mod config;
pub mod db;
pub mod error;
pub mod middleware;
pub mod state;
pub mod jwt;
pub mod dto;
pub mod paystack;
mod wallet;
mod withdrawal;
mod app;
pub mod consumer;

use dotenv::dotenv;
use state::AppState;

use axum;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::error::WalletError;

#[tokio::main]
async fn main() -> Result<(), WalletError> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .init();
    dotenv().ok();

    let config = config::Config::from_env();

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .unwrap();

    let amqp_conn =
        lapin::Connection::connect(&config.rabbitmq_url, lapin::ConnectionProperties::default())
            .await
            .expect("Failed to connect to RabbitMQ");

    let amqp_channel = amqp_conn
        .create_channel()
        .await
        .expect("Failed to create AMQP channel");

    let state = Arc::new(AppState {
        db: pool,
        config: config.clone(),
        amqp_channel: amqp_channel,
        http_client: reqwest::Client::new(),
    });
    
    let app = app::app_router(state.clone());
    
    consumer::start_consumer(state.clone()).await;
    
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8004").await.unwrap();
    axum::serve(listener, app).await.unwrap();

    Ok(())
}
