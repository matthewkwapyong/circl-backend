use serde::{Deserialize, Serialize};
use reqwest::Client;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};

#[derive(Debug, Serialize, Deserialize)]
pub struct PaystackResolveResponse {
    pub status: bool,
    pub message: String,
    pub data: Option<PaystackResolveData>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PaystackResolveData {
    pub account_number: String,
    pub account_name: String,
    pub bank_id: i32,
}

pub async fn resolve_account(
    client: &Client,
    paystack_url: &str,
    secret_key: &str,
    account_number: &str,
    bank_code: &str,
) -> Result<PaystackResolveData, String> {
    let url = format!(
        "{}/bank/resolve?account_number={}&bank_code={}",
        paystack_url.trim_end_matches('/'),
        account_number,
        bank_code
    );

    let mut headers = HeaderMap::new();
    let auth_value = format!("Bearer {}", secret_key);
    let mut auth_header = HeaderValue::from_str(&auth_value)
        .map_err(|e| format!("Invalid auth header: {}", e))?;
    auth_header.set_sensitive(true);
    headers.insert(AUTHORIZATION, auth_header);

    let response: reqwest::Response = client
        .get(&url)
        .headers(headers)
        .send()
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_body = match response.text().await {
            Ok(t) => t,
            Err(_) => String::new(),
        };
        return Err(format!("Paystack returned error status {}: {}", status, error_body));
    }

    let paystack_resp: PaystackResolveResponse = response
        .json::<PaystackResolveResponse>()
        .await
        .map_err(|e| format!("Failed to parse JSON response: {}", e))?;

    if !paystack_resp.status {
        return Err(paystack_resp.message);
    }

    match paystack_resp.data {
        Some(data) => Ok(data),
        None => Err("Response status was true but data was missing".to_string()),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PaystackRecipientResponse {
    pub status: bool,
    pub message: String,
    pub data: Option<PaystackRecipientData>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PaystackRecipientData {
    pub recipient_code: String,
}

#[derive(Debug, Serialize)]
pub struct CreateRecipientRequest<'a> {
    pub r#type: &'static str,
    pub name: &'a str,
    pub account_number: &'a str,
    pub bank_code: &'a str,
    pub currency: &'static str,
}

pub async fn create_transfer_recipient(
    client: &Client,
    paystack_url: &str,
    secret_key: &str,
    account_number: &str,
    bank_code: &str,
    account_name: &str,
) -> Result<String, String> {
    let url = format!("{}/transferrecipient", paystack_url.trim_end_matches('/'));

    let mut headers = HeaderMap::new();
    let auth_value = format!("Bearer {}", secret_key);
    let mut auth_header = HeaderValue::from_str(&auth_value)
        .map_err(|e| format!("Invalid auth header: {}", e))?;
    auth_header.set_sensitive(true);
    headers.insert(AUTHORIZATION, auth_header);

    let body = CreateRecipientRequest {
        r#type: "nuban",
        name: account_name,
        account_number,
        bank_code,
        currency: "NGN",
    };

    let response: reqwest::Response = client
        .post(&url)
        .headers(headers)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_body = match response.text().await {
            Ok(t) => t,
            Err(_) => String::new(),
        };
        return Err(format!("Paystack recipient creation failed with status {}: {}", status, error_body));
    }

    let paystack_resp: PaystackRecipientResponse = response
        .json::<PaystackRecipientResponse>()
        .await
        .map_err(|e| format!("Failed to parse JSON response: {}", e))?;

    if !paystack_resp.status {
        return Err(paystack_resp.message);
    }

    match paystack_resp.data {
        Some(data) => Ok(data.recipient_code),
        None => Err("Recipient response status was true but data was missing".to_string()),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PaystackTransferResponse {
    pub status: bool,
    pub message: String,
    pub data: Option<PaystackTransferData>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PaystackTransferData {
    pub transfer_code: String,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct InitiateTransferRequest<'a> {
    pub source: &'static str,
    pub amount: i64,
    pub recipient: &'a str,
    pub reason: &'static str,
}

pub async fn initiate_transfer(
    client: &Client,
    paystack_url: &str,
    secret_key: &str,
    amount_kobo: i64,
    recipient_code: &str,
) -> Result<PaystackTransferData, String> {
    let url = format!("{}/transfer", paystack_url.trim_end_matches('/'));

    let mut headers = HeaderMap::new();
    let auth_value = format!("Bearer {}", secret_key);
    let mut auth_header = HeaderValue::from_str(&auth_value)
        .map_err(|e| format!("Invalid auth header: {}", e))?;
    auth_header.set_sensitive(true);
    headers.insert(AUTHORIZATION, auth_header);

    let body = InitiateTransferRequest {
        source: "balance",
        amount: amount_kobo,
        recipient: recipient_code,
        reason: "Wallet Withdrawal",
    };

    let response: reqwest::Response = client
        .post(&url)
        .headers(headers)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_body = match response.text().await {
            Ok(t) => t,
            Err(_) => String::new(),
        };
        return Err(format!("Paystack transfer failed with status {}: {}", status, error_body));
    }

    let paystack_resp: PaystackTransferResponse = response
        .json::<PaystackTransferResponse>()
        .await
        .map_err(|e| format!("Failed to parse JSON response: {}", e))?;

    if !paystack_resp.status {
        return Err(paystack_resp.message);
    }

    match paystack_resp.data {
        Some(data) => Ok(data),
        None => Err("Transfer response status was true but data was missing".to_string()),
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PaystackBank {
    pub name: String,
    pub code: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PaystackBankResponse {
    pub status: bool,
    pub message: String,
    pub data: Option<Vec<PaystackBank>>,
}

pub async fn list_banks(
    client: &Client,
    paystack_url: &str,
    secret_key: &str,
) -> Result<Vec<PaystackBank>, String> {
    let url = format!("{}/bank?currency=NGN", paystack_url.trim_end_matches('/'));

    let mut headers = HeaderMap::new();
    let auth_value = format!("Bearer {}", secret_key);
    let mut auth_header = HeaderValue::from_str(&auth_value)
        .map_err(|e| format!("Invalid auth header: {}", e))?;
    auth_header.set_sensitive(true);
    headers.insert(AUTHORIZATION, auth_header);

    let response = client
        .get(&url)
        .headers(headers)
        .send()
        .await
        .map_err(|e| format!("Request failed: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_body = match response.text().await {
            Ok(t) => t,
            Err(_) => String::new(),
        };
        return Err(format!("Paystack list_banks failed with status {}: {}", status, error_body));
    }

    let paystack_resp: PaystackBankResponse = response
        .json::<PaystackBankResponse>()
        .await
        .map_err(|e| format!("Failed to parse JSON response: {}", e))?;

    if !paystack_resp.status {
        return Err(paystack_resp.message);
    }

    match paystack_resp.data {
        Some(data) => Ok(data),
        None => Err("Bank response status was true but data was missing".to_string()),
    }
}

