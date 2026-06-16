use lapin::{ExchangeKind, options::ExchangeDeclareOptions, types::FieldTable};
use reqwest::StatusCode;
use tracing_subscriber::{filter::filter_fn, fmt, prelude::*};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod config;
mod consumer;
mod error;
mod jwt;
mod middleware;
mod routes;
mod state;
mod ws;

use dotenv::dotenv;
use routes::routes;
use sqlx::postgres::PgPoolOptions;
use state::AppState;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), axum::Error> {
    let filter = filter_fn(|metadata| {
        // Only allow DEBUG and ERROR levels
        metadata.level() == &tracing::Level::DEBUG || metadata.level() == &tracing::Level::ERROR
    });

    tracing_subscriber::registry()
        .with(fmt::layer().with_filter(filter))
        .init();

    dotenv().ok();
    let app_config = config::Config::from_env();

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&app_config.database_url)
        .await
        .expect("Failed to connect to Database");

    let amqp_conn = lapin::Connection::connect(
        &app_config.rabbitmq_url,
        lapin::ConnectionProperties::default(),
    )
    .await
    .expect("Failed to connect to RabbitMQ");

    let amqp_channel = amqp_conn
        .create_channel()
        .await
        .expect("Failed to create AMQP channel");
    amqp_channel
        .exchange_declare(
            "app.events",
            ExchangeKind::Topic,
            ExchangeDeclareOptions {
                durable: false,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await
        .expect("Failed to declare exchange");

    let config = aws_config::from_env()
        .endpoint_url(&app_config.r2_url)
        .credentials_provider(aws_sdk_s3::config::Credentials::new(
            app_config.r2_access_key_id.clone(),
            app_config.r2_secret_access_key.clone(),
            None, // session token is not used with R2
            None,
            "R2",
        ))
        .region("auto") // Required by SDK but not used by R2
        .load()
        .await;
    let client =
        redis::Client::open("redis://127.0.0.1:6379").expect("Failed to open redis client");
    let mut con = client.get_connection().map_err(|er| {
        println!("\n\n\n\n\n\n\n {}", er);
    });

    let connection_manager = redis::aio::ConnectionManager::new(client)
        .await
        .map_err(|er| {
            println!("\n\n\n\n\n\n\n {}", er);
        })
        .expect("Failed create redis connection manager");

    let app_state = Arc::new(AppState {
        db: pool,
        config: app_config,
        redis: connection_manager,
        amqp: amqp_channel,
        connections: ws::connection::Connections::new(),
    });

    // spawn consumer
    let consumer_state = Arc::clone(&app_state);
    tokio::spawn(async move {
        loop {
            if let Err(e) = consumer::start(Arc::clone(&consumer_state)).await {
                tracing::error!(error = %e, "Inapp consumer crashed, restarting...");
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
    });

    let app = routes(app_state.clone());

    // app_state
    //     .amqp
    //     .exchange_declare(
    //         "app.events",
    //         ExchangeKind::Topic,
    //         ExchangeDeclareOptions {
    //             durable: true,
    //             ..Default::default()
    //         },
    //         FieldTable::default(),
    //     )
    //     .await
    //     .expect("Failed to declare exchange");

    // tokio::spawn(mqueue_service::start_consumer(app_state.clone()));
    // spawn subscription consumer
    // let sub_state = Arc::clone(&app_state);
    // tokio::spawn(async move {
    //     loop {
    //         if let Err(e) = consumer::subscription::start(Arc::clone(&sub_state)).await {
    //             tracing::error!(error = %e, "Subscription consumer crashed, restarting...");
    //             tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
    //         }
    //     }
    // });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8003").await.unwrap();
    axum::serve(listener, app).await.unwrap();

    Ok(())
}
