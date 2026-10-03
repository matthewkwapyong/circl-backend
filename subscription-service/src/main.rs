mod app;
mod config;
mod consumer;
mod error;
mod jwt;
mod middleware;
mod model;
mod paystack;
mod plans;
mod shared;
mod state;
mod subscription;
mod webhook;
mod bg_task;
mod telemetry;

// use shared::;

use tracing_subscriber::{filter::filter_fn, fmt, prelude::*};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use app::app_router;
use dotenv::dotenv;
use sqlx::postgres::PgPoolOptions;
use state::AppState;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), axum::Error> {
    dotenv().ok();
    let _ = rustls::crypto::ring::default_provider().install_default();

    let app_config = config::Config::from_env();
    telemetry::init_telemetry("subscription-service", &app_config.otlp_endpoint);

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

    let app_state = Arc::new(AppState {
        db: pool,
        config: app_config,
        amqp: amqp_channel,
    });
    
    let cleanup_state = Arc::clone(&app_state);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(
            tokio::time::Duration::from_secs(60 * 60) // every hour
        );
        loop {
            interval.tick().await;
            if let Err(e) = bg_task::start_cleanup_job(&cleanup_state).await {
                tracing::error!(
                    error = %e,
                    "Failed to clean up expired member access"
                );
            }
        }
    });

    let consumer_state = Arc::clone(&app_state);
    tokio::spawn(async move {
        loop {
            if let Err(e) = consumer::community::start(Arc::clone(&consumer_state)).await {
                tracing::error!(error = %e, "Inapp consumer crashed, restarting...");
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
    });

    let status_consumer_state = Arc::clone(&app_state);
    tokio::spawn(async move {
        loop {
            if let Err(e) = consumer::user_status::start(Arc::clone(&status_consumer_state)).await {
                tracing::error!(error = %e, "User status consumer crashed, restarting...");
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
    });

    let app = app_router(app_state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8002").await.unwrap();
    axum::serve(listener, app).await.unwrap();

    telemetry::shutdown_telemetry();

    Ok(())
}

// pub async fn verify_user_exists(
//     http: &reqwest::Client,
//     auth_service_url: &str,
//     internal_secret: &str,
//     user_id: &str,
// ) -> Result<dto::requests::User, CommunityError> {
//     let res = http
//         .get(format!(
//             "{}/auth/internal/users/{}",
//             auth_service_url, user_id
//         ))
//         .header("x-internal-secret", internal_secret)
//         .send()
//         .await
//         .map_err(|e| {
//             tracing::error!(e=%e);
//             CommunityError::Internal
//         })?;

//     match res.status() {
//         StatusCode::OK => {
//             let user: dto::requests::User =
//                 res.json().await.map_err(|e| {
//                     tracing::error!(
//                         error = %e,
//                         "Failed to parse user from response"
//                     );
//                     CommunityError::Internal
//                 })?;
//             Ok(user)
//         }
//         StatusCode::NOT_FOUND => Err(CommunityError::NotFound),
//         _ => Err(CommunityError::Internal),
//     }
// }

// pub fn generate_slug(name: &str) -> String {
//     name.to_lowercase()
//         .chars()
//         .map(|c| if c.is_alphanumeric() { c } else { '-' })
//         .collect::<String>()
//         .split('-')
//         .filter(|s| !s.is_empty())
//         .collect::<Vec<_>>()
//         .join("-")
// }
