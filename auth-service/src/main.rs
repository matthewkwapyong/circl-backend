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
pub mod user;
mod validator;
mod telemetry;

use axum::{
    Router,
    http::{
        HeaderValue,
        header::{AUTHORIZATION, CONTENT_TYPE},
        method::Method,
    },
    response::IntoResponse,
};
use dotenv::dotenv;
use sqlx::postgres::PgPoolOptions;
mod bg_task;
mod config;

mod state;
use axum::routing::get;
use config::Config;
use lapin;
use state::AppState;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tracing_subscriber::{filter::filter_fn, fmt, prelude::*};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), axum::Error> {
    dotenv().ok();
    let _ = rustls::crypto::ring::default_provider().install_default();

    
    let app_config = Config::from_env();
    telemetry::init_telemetry("auth-service", &app_config.otlp_endpoint);

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .expect("Failed to connect to Database");

    let cors_layer = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_origin(app_config.frontend_url.parse::<HeaderValue>().unwrap())
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);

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
    let aws_config = aws_config::from_env()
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

    let s3_client = aws_sdk_s3::Client::new(&aws_config);

    let redis_client = redis::Client::open(app_config.redis_url.as_str()).expect("Failed to open redis client");
    let redis_manager = redis::aio::ConnectionManager::new(redis_client)
        .await
        .expect("Failed to create redis connection manager");

    let app_state = Arc::new(AppState {
        db: pool,
        redis: redis_manager,
        config: app_config,
        amqp: amqp_channel,
        s3: s3_client,
    });

    // build our application with a route
    let app = Router::new()
        // `GET /` goes to `root`
        .nest("/auth", router::auth_router())
        .nest("/user", user::router::user_router())
        .route("/health", get(health_handler))
        .with_state(app_state)
        .layer(cors_layer);
    // run our app with hyper, listening globally on port 3000
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await.unwrap();
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();

    telemetry::shutdown_telemetry();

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
