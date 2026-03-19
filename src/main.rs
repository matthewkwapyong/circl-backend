use axum::{
    Json, Router,
    extract::State,
    http::{
        HeaderValue, StatusCode,
        header::{AUTHORIZATION, CONTENT_TYPE},
        method::Method,
    },
    routing::{get, post},
};
use dotenv::dotenv;
use reqwest::header::{ACCESS_CONTROL_ALLOW_CREDENTIALS, ACCESS_CONTROL_ALLOW_ORIGIN};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Pool, Postgres, postgres::PgPoolOptions};
mod auth;
mod config;
mod jwt;
mod middleware;
mod rbac;
mod state;
use config::Config;
use state::AppState;

use tower_http::cors::CorsLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), axum::Error> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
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
    let app_state = Arc::new(AppState {
        db: pool,
        config: app_config,
    });

    // build our application with a route
    let app = Router::new()
        // `GET /` goes to `root`
        .nest("/auth", auth::router::user_router())
        .with_state(app_state)
        .layer(cors_layer);

    // run our app with hyper, listening globally on port 3000
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await.unwrap();
    axum::serve(listener, app).await.unwrap();

    Ok(())
}

// basic handler that responds with a static string
async fn root(State(state): State<PgPool>) {}
