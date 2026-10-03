mod app;
mod config;
mod error;
mod middleware;
mod proxy;
mod routes;
mod state;
mod ws;
mod telemetry;
use dotenv;
use reqwest;
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use std::net::SocketAddr;
use tracing_subscriber::{filter::filter_fn, fmt, prelude::*};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::state::AppState;
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv::dotenv().ok();
    let _ = rustls::crypto::ring::default_provider().install_default();

    let config = config::Config::from_env();
    telemetry::init_telemetry("api-gateway", &config.otlp_endpoint);

    let http_client = reqwest::Client::builder()
         .connection_verbose(false)
         .connect_timeout(std::time::Duration::from_secs(5))
         .timeout(std::time::Duration::from_secs(30))
         .pool_max_idle_per_host(20)
         .redirect(reqwest::redirect::Policy::none()) // Don't follow redirects (needed for OAuth flows)
         .build()
         .expect("Failed to build HTTP client");

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .expect("Failed to connect to Database");

    let state = Arc::new(AppState {
        db: pool,
        config: config,
        http_client: http_client,
    });

    let app = app::build_app(Arc::clone(&state));

    let addr: SocketAddr = format!("0.0.0.0:{}", 7999)
        .parse()
        .expect("Invalid address");

    tracing::info!("API Gateway running on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    telemetry::shutdown_telemetry();

    Ok(())
}
