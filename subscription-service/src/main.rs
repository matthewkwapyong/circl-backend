mod app;
mod config;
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

use tracing_subscriber::{filter::filter_fn, fmt, prelude::*};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use app::app_router;
use dotenv::dotenv;
use sqlx::postgres::PgPoolOptions;
use state::AppState;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), axum::Error> {
    // tracing_subscriber::registry()
    //     .with(tracing_subscriber::fmt::layer())
    //     .init();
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

    let app_state = Arc::new(AppState {
        db: pool,
        config: app_config,
        amqp: amqp_channel,
    });

    let app = app_router(app_state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8002").await.unwrap();
    axum::serve(listener, app).await.unwrap();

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
