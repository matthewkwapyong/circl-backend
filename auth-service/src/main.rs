mod controller;
mod db;
mod dto;
pub mod error;
mod fingerprint;
pub mod jwt;
mod middleware;
mod model;
mod oauth;
pub mod router;
mod validator;

use axum::{
    Router, http::{
        HeaderValue,
        header::{AUTHORIZATION, CONTENT_TYPE},
        method::Method,
    }, response::IntoResponse,
};
use dotenv::dotenv;
use sqlx::postgres::PgPoolOptions;
mod bg_task;
mod config;

mod state;
use config::Config;
use state::AppState;
use axum::routing::get;
use lapin;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use tracing_subscriber::{prelude::*, fmt, filter::filter_fn};

#[tokio::main]
async fn main() -> Result<(), axum::Error> {
    let filter = filter_fn(|metadata| {
        // Only allow DEBUG and ERROR levels
        metadata.level() == &tracing::Level::DEBUG || 
        metadata.level() == &tracing::Level::ERROR
    });

    tracing_subscriber::registry()
        .with(fmt::layer().with_filter(filter))
        .init();

    dotenv().ok();

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .expect("Failed to connect to Database");

    let cors_layer = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_origin("http://localhost:4000".parse::<HeaderValue>().unwrap())
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);

    let app_config = Config::from_env();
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
    bg_task::start_cleanup_job(pool.clone());
    let app_state = Arc::new(AppState {
        db: pool,
        config: app_config,
        amqp: amqp_channel,
    });

    // build our application with a route
    let app = Router::new()
        // `GET /` goes to `root`
        .nest("/auth", router::user_router())
        .route("/health", get(health_handler))

        .with_state(app_state)
        .layer(cors_layer);
    // run our app with hyper, listening globally on port 3000
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await.unwrap();
    axum::serve(listener, app).await.unwrap();

    Ok(())
}

// basic handler that responds with a static string
pub async fn health_handler() -> impl IntoResponse {
    axum::Json(serde_json::json!({
        "status": "ok",
        "service": "api-gateway",
        "version": env!("CARGO_PKG_VERSION")
    }))
}
