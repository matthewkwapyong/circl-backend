use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::types::BigDecimal;

#[derive(Deserialize, Serialize)]
pub struct CreatePlanDto {
    pub owner_id: String,
    pub community_id: String,
    pub name: String,
    pub description: String,
    pub price: f64,
    pub interval: String,
    pub currency: String,
    pub created_at: NaiveDateTime,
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
    pub status: String,
    pub message: String,
    pub data: CreatePaystackPlanResponseData,
}

#[derive(Serialize, Deserialize)]
pub struct CreatePaystackPlanResponseData {
    pub name: String,
    pub amount: BigDecimal,
    pub interval: String,
    pub integration: u32,
    pub domain: String,
    pub plan_code: String,
    pub send_invoices: bool,
    pub send_sms: bool,
    pub hosted_page: bool,
    pub currency: String,
    pub id: i32,
    pub created_at: String, // You might want to use chrono::DateTime<chrono::Utc> for better date handling
    pub updated_at: String, // You might want to use chrono::DateTime<chrono::Utc> for better date handling
}
