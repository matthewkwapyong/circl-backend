use lapin::{ExchangeKind, options::ExchangeDeclareOptions, types::FieldTable};
use reqwest::StatusCode;
use tracing_subscriber::{filter::filter_fn, fmt, prelude::*};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod app;
mod community;
mod community_shared;
mod config;
mod consumer;
mod dto;
mod error;
mod jwt;
mod middleware;
// mod mqueue_service;
mod posts;
mod state;
mod bg_task;
mod telemetry;

use dotenv::dotenv;
use error::CommunityError;
use sqlx::postgres::PgPoolOptions;
use state::AppState;
use std::sync::Arc;
use rustls;

use crate::app::app_router;
use aws_sdk_s3 as s3;

#[tokio::main]
async fn main() -> Result<(), axum::Error> {
    dotenv().ok();
    let app_config = config::Config::from_env();
    telemetry::init_telemetry("community-service", &app_config.otlp_endpoint);
    let _ = rustls::crypto::ring::default_provider().install_default();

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

    let client = s3::Client::new(&config);

    let app_state = Arc::new(AppState {
        db: pool,
        config: app_config,
        s3: client,
        amqp: amqp_channel,
    });

    let app = app_router(app_state.clone());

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
    let sub_state = Arc::clone(&app_state);
    tokio::spawn(async move {
        loop {
            if let Err(e) = consumer::subscription::start(Arc::clone(&sub_state)).await {
                tracing::error!(error = %e, "Subscription consumer crashed, restarting...");
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
    });

    // spawn deletion consumer
    let del_state = Arc::clone(&app_state);
    tokio::spawn(async move {
        loop {
            if let Err(e) = consumer::deletion::start(Arc::clone(&del_state)).await {
                tracing::error!(error = %e, "Deletion consumer crashed, restarting...");
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
    });

    // spawn trending calculator task
    let trending_state = Arc::clone(&app_state);
    tokio::spawn(async move {
        bg_task::start_trending_calculator(trending_state).await;
    });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8001").await.unwrap();
    axum::serve(listener, app).await.unwrap();

    telemetry::shutdown_telemetry();

    Ok(())
}

pub async fn verify_user_exists(
    http: &reqwest::Client,
    auth_service_url: &str,
    internal_secret: &str,
    user_id: &str,
) -> Result<dto::requests::User, CommunityError> {
    let res = http
        .get(format!(
            "{}/auth/internal/users/{}",
            auth_service_url, user_id
        ))
        .header("x-internal-secret", internal_secret)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(e=%e);
            CommunityError::Internal
        })?;

    match res.status() {
        StatusCode::OK => {
            let user: dto::requests::User = res.json().await.map_err(|e| {
                tracing::error!(
                    error = %e,
                    "Failed to parse user from response"
                );
                CommunityError::Internal
            })?;
            Ok(user)
        }
        StatusCode::NOT_FOUND => Err(CommunityError::NotFound),
        _ => Err(CommunityError::Internal),
    }
}

pub fn generate_slug(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
