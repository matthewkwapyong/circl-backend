pub mod config;
mod consumer;
pub mod db;
pub mod error;
pub mod templates;
mod telemetry;
use config::Config;
use dotenv::dotenv;
use error::NotificationError;

use lapin::{
    Channel, ExchangeKind,
    options::{ExchangeDeclareOptions, QueueBindOptions, QueueDeclareOptions},
    types::{AMQPValue, FieldTable},
};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, Tokio1Executor};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

pub struct AppState {
    pub db: PgPool,
    // pub email: Arc<dyn EmailProvider>,
    pub mailer: AsyncSmtpTransport<Tokio1Executor>,
    pub config: Config,
    pub amqp_channel: Channel,
}

#[tokio::main]
async fn main() -> Result<(), NotificationError> {
    dotenv().ok();
    let _ = rustls::crypto::ring::default_provider().install_default();

    let config = Config::from_env();
    telemetry::init_telemetry("email-service", &config.otlp_endpoint);

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .unwrap();

    let creds = Credentials::new(
        config.smtp_username.to_owned(),
        config.smtp_password.to_owned(),
    );
    let mailer = AsyncSmtpTransport::<Tokio1Executor>::relay(&config.smtp_url)
        .unwrap()
        .credentials(creds)
        .build();

    let amqp_conn =
        lapin::Connection::connect(&config.rabbitmq_url, lapin::ConnectionProperties::default())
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

    let mut args = FieldTable::default();
    args.insert(
        "x-dead-letter-exchange".into(),
        AMQPValue::LongString("".into()), // default exchange
    );
    args.insert(
        "x-dead-letter-routing-key".into(),
        AMQPValue::LongString("notification.email.dlq".into()),
    );

    amqp_channel
        .queue_declare(
            "notification.email",
            QueueDeclareOptions {
                durable: false,
                ..Default::default()
            },
            args,
        )
        .await
        .expect("Failed to declare queue");

    amqp_channel
        .queue_declare(
            "notification.email.dlq",
            QueueDeclareOptions {
                durable: true,
                ..Default::default()
            },
            FieldTable::default(),
        )
        .await
        .expect("queue_declare");

    amqp_channel
        .queue_bind(
            "notification.email", // queue name
            "app.events",         // exchange name
            "email.*",            // routing key pattern
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .expect("queue_bind");
    amqp_channel
        .queue_bind(
            "notification.email", // queue name
            "app.events",         // exchange name
            "subscription.*",            // routing key pattern
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .expect("queue_bind");

    let state = Arc::new(AppState {
        db: pool,
        mailer,
        config: config.clone(),
        amqp_channel: amqp_channel,
    });

    consumer::consumer::start_consumer(state).await?;
    
    telemetry::shutdown_telemetry();
    
    Ok(())
}

