#![allow(non_snake_case)]	
#![allow(dead_code)]
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
#[derive(Deserialize, Serialize,Debug)]
pub struct CreatePlanDto {
    pub owner_id: String,
    pub community_id: String,
    pub name: String,
    pub description: String,
    pub price: bigdecimal::BigDecimal,
    pub interval: String,
    pub currency: String,
    pub created_at: NaiveDateTime,
}

#[derive(Deserialize, Serialize)]
pub struct UpdatePlanDto {
    pub name: Option<String>,
    pub description: Option<String>,
    pub price: Option<bigdecimal::BigDecimal>,
    pub interval: Option<String>,
    pub currency: Option<String>,
}

pub struct SubscribeDto {
    user_id: String,
    community_id: String,
    interval: String,
    plan_id: String,
}

pub struct CreatePaystackPlanDto {
    pub name: String,
    pub description: String,
    pub amount: f64,
    pub interval: String,
    pub currency: String,
}

#[derive(Serialize, Deserialize)]
pub struct CreatePaystackPlanResponse {
    pub status: bool,
    pub message: String,
    pub data: CreatePaystackPlanResponseData,
}

#[derive(Serialize, Deserialize)]
pub struct CreatePaystackPlanResponseData {
    pub name: String,
    pub amount: bigdecimal::BigDecimal,
    pub interval: String,
    pub integration: u32,
    pub domain: String,
    pub plan_code: String,
    pub send_invoices: bool,
    pub send_sms: bool,
    pub hosted_page: bool,
    pub currency: String,
    pub id: i32,
    pub createdAt: String, // You might want to use chrono::DateTime<chrono::Utc> for better date handling
    pub updatedAt: String, // You might want to use chrono::DateTime<chrono::Utc> for better date handling
}
#[derive(Serialize, Deserialize, Debug, Clone, sqlx::FromRow)]
pub struct SubscriptionPlan {
    pub id: String,
    pub community_id: String,
    pub name: String,
    pub amount: bigdecimal::BigDecimal,
    pub currency: String,
    pub interval: String,
    pub is_active: bool,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}
