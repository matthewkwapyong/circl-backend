use serde::{Serialize,Deserialize};
use chrono::NaiveDateTime;

#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub user_id: String,
    pub community_id: String,
    pub plan_id: String,
    pub interval: String,
    pub status: String,
    pub paystack_subscription_code: Option<String>,
    pub paystack_customer_code: Option<String>,
    pub paystack_email_token: Option<String>,
    pub current_period_start: Option<NaiveDateTime>,
    pub current_period_end: Option<NaiveDateTime>,
    pub cancelled_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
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

#[derive(Serialize, Deserialize, Debug, Clone, sqlx::FromRow)]
pub struct PaystackCustomerData {
    pub user_id: String,
    pub paystack_customer_id: Option<String>,
    pub paystack_customer_code: String,
    pub created_at: NaiveDateTime,
}
