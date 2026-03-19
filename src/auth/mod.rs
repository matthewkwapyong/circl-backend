use axum::{
    extract,
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, postgres::PgPoolOptions};
use jsonwebtoken::{encode, Algorithm, Header, EncodingKey};


pub mod router;
pub mod error;
pub mod jwt;
mod dto;
mod model;
mod db;
mod controller;
mod oauth;
mod validator;