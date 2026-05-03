use chrono::NaiveDate;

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

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SubscriptionPlan {
    pub id: String,
    pub community_id: String,
    pub name: String,
    pub price: f64,
    pub currency: String,
    pub interval: String,
    pub is_active: bool,
    pub created_at: NaiveDate,
}