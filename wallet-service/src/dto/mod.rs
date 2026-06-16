use bigdecimal::BigDecimal;
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
pub struct WalletDto {
    pub id: String,
    pub owner_id: String,
    pub currency: String,
    pub created_at: NaiveDateTime,
    pub balance: Option<BigDecimal>,
    pub recent_transactions: Vec<TransactionDto>,
}

#[derive(serde::Deserialize)]
pub struct CursorQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Serialize, Deserialize)]
pub struct PaginatedResponse<T> {
    pub data: Vec<T>,
    pub next_cursor: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct TransactionDto {
	pub id: String,
    pub wallet_id: String,
    pub type_: String,
    pub amount: BigDecimal,
    pub currency: String,
    pub description: String,
    pub reference: String,
    pub metadata: Option<serde_json::Value>,
    pub created_at: NaiveDateTime
}

#[derive(Serialize, Deserialize, Clone)]
pub struct WithdrawalDto {
    pub id: String,
    pub wallet_id: String,
    pub amount: BigDecimal,
    pub currency: String,
    pub description: String,
    pub reference: String,
    pub metadata: Option<serde_json::Value>,
    pub created_at: NaiveDateTime,
    pub status: String,
    pub paystack_transfer_code: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct WithdrawRequest {
    pub amount: BigDecimal,
    pub bank_code: String,
    pub account_number: String,
    pub account_name: String,
}
