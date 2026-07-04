mod app;
pub mod config;
pub mod consumer;
pub mod db;
pub mod dto;
pub mod error;
pub mod jwt;
pub mod middleware;
pub mod paystack;
pub mod state;
mod wallet;
mod withdrawal;

use dotenv::dotenv;
use state::AppState;

use axum;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use tracing_subscriber::{prelude::*, fmt, filter::filter_fn};
use crate::error::WalletError;

#[tokio::main]
async fn main() -> Result<(), WalletError> {
    let filter = filter_fn(|metadata| {
        // Only allow DEBUG and ERROR levels
        metadata.level() == &tracing::Level::DEBUG || metadata.level() == &tracing::Level::ERROR
    });

    tracing_subscriber::registry()
        .with(fmt::layer().with_filter(filter))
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
