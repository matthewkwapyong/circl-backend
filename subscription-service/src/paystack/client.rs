use crate::shared::dto::{
    CreateCustomerDto, CreateCustomerResponse, InitializeTransactionDto, TransactionResponse,
};
use crate::error::SubscriptionError;
pub struct PaystackClient;

impl PaystackClient {
    pub async fn initialize_subscription_payment(
        client: &reqwest::Client,
        api_key: String,
        body: InitializeTransactionDto,
    ) -> Result<TransactionResponse, SubscriptionError> {
        let url = "https://api.paystack.co/transaction/initialize";
        let response = client
            .post(url)
            .header("Authorization", format!("Bearer {}", api_key))
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                tracing::error!("Failed to initialize subscription payment: {}", err);
                SubscriptionError::Internal
            })?;
        if !response.status().is_success() {
            return Err(SubscriptionError::Internal);
        }

        let response_body = response
            .json::<TransactionResponse>()
            .await
            .map_err(|err| {
                tracing::error!("Failed to parse subscription payment response: {}", err);
                SubscriptionError::Internal
            })?;

        Ok(response_body)
    }
    pub async fn create_paystack_customer(
        client: reqwest::Client,
        api_key: &str,
        user_id: &str,
        auth_service_url: &str,
        internal_secret: &str,
    ) -> Result<CreateCustomerResponse, SubscriptionError> {
        let user = crate::shared::get_full_user_auth_service(
            &client,
            &auth_service_url,
            &internal_secret,
            &user_id,
        )
        .await?;

        let url = "https://api.paystack.co/customer";
        let body = CreateCustomerDto {
            email: user.email,
            first_name: user.firstname.unwrap_or_default(),
            last_name: user.lastname.unwrap_or_default(),
            phone: None,
        };

        let response = client
            .post(url)
            .header("Authorization", format!("Bearer {}", api_key))
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                tracing::error!("Failed to create paystack customer: {}", err);
                SubscriptionError::Internal
            })?;

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            tracing::error!("Paystack customer creation failed: {}", error_text);
            return Err(SubscriptionError::Internal);
        }
        let response_body = response
            .json::<CreateCustomerResponse>()
            .await
            .map_err(|err| {
                tracing::error!("Failed to parse customer creation response: {}", err);
                SubscriptionError::Internal
            })?;

        Ok(response_body)
    }

    pub async fn disable_subscription(
        client: reqwest::Client,
        api_key: &str,
        code: String,
        token: String,
    ) -> Result<(), SubscriptionError> {
        let url = "https://api.paystack.co/subscription/disable";
        let body = serde_json::json!({
            "code": code,
            "token": token
        });

        let response = client
            .post(url)
            .header("Authorization", format!("Bearer {}", api_key))
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                tracing::error!("Failed to disable subscription on paystack: {}", err);
                SubscriptionError::Internal
            })?;

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            tracing::error!("Paystack disable subscription failed: {}", error_text);
            return Err(SubscriptionError::Internal);
        }

        Ok(())
    }

    pub async fn enable_subscription(
        client: reqwest::Client,
        api_key: &str,
        code: String,
        token: String,
    ) -> Result<(), SubscriptionError> {
        let url = "https://api.paystack.co/subscription/enable";
        let body = serde_json::json!({
            "code": code,
            "token": token
        });

        let response = client
            .post(url)
            .header("Authorization", format!("Bearer {}", api_key))
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                tracing::error!("Failed to enable subscription on paystack: {}", err);
                SubscriptionError::Internal
            })?;

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            tracing::error!("Paystack enable subscription failed: {}", error_text);
            return Err(SubscriptionError::Internal);
        }

        Ok(())
    }
}
