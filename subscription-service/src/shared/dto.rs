use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct TransactionMetadata {
    pub user_id: String,
    pub community_id: String,
    pub interval: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct InitializeTransactionDto {
    pub email: String,
    pub amount: bigdecimal::BigDecimal, // Price in kobo (multiply by 100)
    pub plan: String,                   // Paystack plan code
    pub metadata: TransactionMetadata,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TransactionResponseData {
    pub authorization_url: String,
    pub access_code: String,
    pub reference: String,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct TransactionResponse {
    pub status: bool,
    pub message: String,
    pub data: TransactionResponseData,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CreateCustomerDto {
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub phone: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InternalUserFullDto {
    pub id: String,
    pub firstname: Option<String>,
    pub lastname: Option<String>,
    pub username: Option<String>,
    pub email: String,
}
#[derive(Serialize, Deserialize)]
pub struct CustomerData {
    pub id: i64,
    pub customer_code: String,
    pub email: String,
    pub identified: bool,
    pub domain: String,
    pub integration: i64,
    pub createdAt: String,
    pub updatedAt: String,
}
#[derive(Serialize, Deserialize)]
pub struct CreateCustomerResponse {
    pub data: CustomerData,
    pub message: String,
    pub status: bool,
}

#[derive(Serialize, Deserialize)]
struct Authorization1 {
    account_name: (),
    authorization_code: String,
    bank: String,
    bin: String,
    brand: String,
    card_type: String,
    channel: String,
    country_code: String,
    exp_month: String,
    exp_year: String,
    last4: String,
    reusable: bool,
    signature: String,
}
#[derive(Serialize, Deserialize)]
struct Customer1 {
    customer_code: String,
    email: String,
    first_name: Option<String>,
    id: i64,
    international_format_phone: (),
    last_name: Option<String>,
    metadata: Option<String>,
    phone: Option<String>,
    risk_action: String,
}
#[derive(Serialize, Deserialize)]
struct History1 {
    message: String,
    time: i64,
    r#type: String,
}
#[derive(Serialize, Deserialize)]
struct Log1 {
    attempts: i64,
    errors: i64,
    history: Vec<History1>,
    mobile: bool,
    start_time: i64,
    success: bool,
    time_spent: i64,
}

#[derive(Serialize, Deserialize)]
struct VerifyTransactionData {
    amount: i64,
    authorization: Authorization1,
    channel: String,
    createdAt: NaiveDateTime,
    created_at: String,
    currency: String,
    customer: Customer1,
    domain: String,
    fees: i64,
    gateway_response: String,
    id: i64,
    ip_address: String,
    log: Log1,
    metadata: String,
    paidAt: NaiveDateTime,
    paid_at: String,
    reference: String,
    requested_amount: i64,
    status: String,
    transaction_date: String,
}

#[derive(Serialize, Deserialize)]
struct VerifyTransaction {
    data: VerifyTransactionData,
    message: String,
    status: bool,
}
