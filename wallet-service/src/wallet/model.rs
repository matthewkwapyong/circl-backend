use bigdecimal::BigDecimal;
use chrono::NaiveDateTime;
use sqlx::FromRow;

#[derive(FromRow)]
pub struct Wallet {
    pub id: String,
    pub owner_id: String,
    pub currency: String,
    pub created_at: NaiveDateTime,
}
#[derive(FromRow)]
pub struct LedgerEntry {
    pub id: String,
    pub wallet_id: String,
    #[sqlx(rename = "type")]
    pub type_: String,
    pub amount: BigDecimal,
    pub currency: String,
    pub description: String,
    pub reference: String,
    pub metadata: serde_json::Value,
    pub created_at: NaiveDateTime,
}

#[derive(FromRow)]
pub struct Withdrawal {
    pub id: String,
    pub wallet_id: String,
    pub amount: BigDecimal,
    pub currency: String,
    pub status: String,
    pub bank_code: String,
    pub account_number: String,
    pub account_name: String,
    pub paystack_transfer_code: Option<String>,
    pub paystack_recipient_code: Option<String>,
    pub failure_reason: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}