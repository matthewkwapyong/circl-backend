use crate::dto::CreatePlanDto;
use crate::error::SubscriptionError;
use crate::{AppState, dto};
use axum::{Json, extract::State, response::IntoResponse};
use std::sync::Arc;

#[axum::debug_handler]
pub async fn create_plan(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(create_plan): Json<CreatePlanDto>,
) -> Result<impl IntoResponse, SubscriptionError> {
    let secret = headers
        .get("x-internal-secret")
        .and_then(|v| v.to_str().ok())
        .ok_or(SubscriptionError::Forbidden)?;

    if secret != state.config.internal_secret {
        return Err(SubscriptionError::Forbidden);
    }

    // Verify community exists
    let client = reqwest::Client::new();
    let check_community_exists = client
        .get(format!(
            "{}/community/verify/{}",
            state.config.community_service_url, create_plan.community_id
        ))
        .header("x-internal-secret", state.config.internal_secret)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(e=%e, "Failed to verify community");
            SubscriptionError::Internal
        })?;
    if check_community_exists.status() != reqwest::StatusCode::CREATED {
        tracing::error!(
            "Failed to verify community: status code {}",
            check_community_exists.status()
        );
        return Err(SubscriptionError::Internal);
    }

    if create_plan.price < 0.0 {
        return Err(SubscriptionError::InvalidToken);
    }
    if create_plan.interval != "monthly" && create_plan.interval != "yearly" {
        return Err(SubscriptionError::InvalidValue);
    }
    // let plan_name = format!("{} - {}", plan.name, plan.interval);

    let plan = serde_json::json!({
        "name": create_plan.name,
        "description": create_plan.description,
        "amount": (create_plan.price * 100.0) as u64,
        "interval": create_plan.interval,
        "currency": create_plan.currency,
    });

    let response = client
        .post(format!("{}/plan", state.config.paystack_url))
        .header(
            "Authorization",
            format!("Bearer {}", state.config.paystack_secret_key),
        )
        .json(&plan)
        .send()
        .await
        .map_err(|err| {
            tracing::error!(error=%err,"Failed to create plan");
            SubscriptionError::Internal
        });
    if response.is_ok() {
        let response = response.unwrap();
        if response.status() != reqwest::StatusCode::CREATED {
            tracing::error!("Failed to create plan: status code {}", response.status());
            return Err(SubscriptionError::Internal);
        }
        let response = response
            .json::<dto::CreatePaystackPlanResponse>()
            .await
            .unwrap();
        if response.status == "created" {
            sqlx::query!(r#"
         		INSERT INTO subscription.subscription_plans (id,community_id,name,paystack_plan_code,interval,amount,currency)
         		VALUES ($1, $2, $3, $4, $5, $6, $7)
         	"#,
         		&format!("{}", response.data.id),
         		create_plan.community_id,
         		response.data.name,
         		response.data.plan_code,
         		response.data.interval,
         		response.data.amount,
         		response.data.currency,
        	)
        	.execute(&state.db)
        	.await
        	.map_err(|err| {
        		tracing::error!(error=%err,"Failed to insert plan");
        		SubscriptionError::Internal
        	})?;
            return Ok(Json(response));
        }
        return Ok(Json(response));
    }
    Ok(Json(serde_json::Value::Bool(false)))
}

pub async fn create_subsciption(
    State(state): State<Arc<AppState>>,
) -> Result<(), SubscriptionError> {
    Ok(())
}
