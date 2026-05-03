use chrono::{NaiveDate, NaiveDateTime};
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Subscription {
    pub id: String,
    pub user_id: String,
    pub community_id: String,
    pub plan_id: String,
    pub status: String,
    pub started_at: NaiveDate,
    pub expires_at: Option<NaiveDate>,
    pub cancelled_at: Option<NaiveDate>,
    pub created_at: NaiveDate,
}

#[derive(Serialize, Deserialize, Debug, Clone, sqlx::FromRow)]
pub struct SubscriptionPlan {
    pub id: String,
    pub community_id: String,
    pub name: String,
    pub amount: bigdecimal::BigDecimal,
    pub paystack_plan_code: String,
    pub currency: String,
    pub interval: String,
    pub is_active: bool,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}