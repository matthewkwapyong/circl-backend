use super::dto::{CreatePaystackPlanResponse, CreatePlanDto, UpdatePlanDto}; // Add UpdatePlanDto
use crate::error::SubscriptionError;
use crate::plans::dto;
use crate::plans::model::SubscriptionPlan;
use crate::{AppState, shared::Claims};
use axum::{
    Extension, Json,
    extract::{Path, State},
    response::IntoResponse,
};
use bigdecimal::ToPrimitive;
use std::sync::Arc;
async fn get_owner(
    client: &reqwest::Client,
    community_id: &str,
    community_service_url: &str,
    internal_secret: &str,
) -> Result<String, SubscriptionError> {
    let owner_verification_url = format!(
        "{}/community/verify/{}/owner",
        community_service_url, community_id
    );
    let owner = client
        .get(&owner_verification_url)
        .header("x-internal-secret", internal_secret)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(e=%e, "Failed to verify community ownership at {}", owner_verification_url);
            SubscriptionError::Internal
        })?;

    if owner.status() != reqwest::StatusCode::OK {
        tracing::error!(
            "Failed to verify community ownership: status code {}",
            owner.status()
        );
        return Err(SubscriptionError::Forbidden);
    }
    let owner_json = owner.json::<serde_json::Value>().await.unwrap_or_default();
    let owner_id = owner_json["id"].as_str().unwrap_or_default().to_string();

    Ok(owner_id)
}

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
    	println!("Internal secret mismatch: {}", secret);
        return Err(SubscriptionError::Forbidden);
    }

    // Verify community exists
    // let owner_id = get_owner(&reqwest::Client::new(), &state.config.community_service_url, &create_plan.community_id, &state.config.internal_secret).await?;
    // if owner_id != create_plan.owner_id {
    //     return Err(SubscriptionError::Forbidden);
    // }
    
    if create_plan.price < 0 {
        return Err(SubscriptionError::InvalidToken);
    }
    if create_plan.interval != "monthly" && create_plan.interval != "yearly" {
        return Err(SubscriptionError::InvalidValue);
    }
    // // let plan_name = format!("{} - {}", plan.name, plan.interval);
    // println!("\n\n\n\n\n\n\n\n {:?}",create_plan);
    // println!("\n\n\n\n\n\n\n\n {:?}",create_plan.price.clone() * 100);
    // let float_val: f64 = create_plan.eprice.clone().to_f64().unwrap_or_default();
    // let int_val: i64 = create_plan.price.clone().to_i64().unwrap_or_default();
    // println!("\n\n\n\n\n\n\n\n {:?}",float_val);
    // println!("\n\n\n\n\n\n\n\n {:?}",int_val);
    let amount: bigdecimal::BigDecimal = create_plan.price * 100;
    
    let plan = serde_json::json!({
        "name":format!("{} - {}", create_plan.name, create_plan.interval),
        "description": format!("Subscription plan for {} - {}", create_plan.name, create_plan.interval),
        "amount": amount.to_i64().unwrap_or_default(),
        "interval": create_plan.interval,
        "currency": "NGN"
    });
    println!("\n\n\n\n\n\n\n\n {:?}",plan.to_string());
    
    let client = reqwest::Client::new();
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
        })?;

    if response.status() != reqwest::StatusCode::CREATED {
        tracing::error!("Failed to create plan: status code {}", response.status());
        println!("\n\n\n\n\n\n\n\n\n\n\n {:?}",response.text().await);
        
        return Err(SubscriptionError::Internal);
    }
    let response = response.json::<CreatePaystackPlanResponse>().await.unwrap();
    if !response.status {
        return Err(SubscriptionError::Internal);
    }
    let amount_val = response.data.amount / bigdecimal::BigDecimal::from(100);
    let plan = sqlx::query_as!(SubscriptionPlan ,r#"
     		INSERT INTO subscription.subscription_plans (id,community_id,name,paystack_plan_code,interval,amount,currency)
     		VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING *
     	"#,
     		&format!("{}", response.data.id),
     		create_plan.community_id,
     		response.data.name,
     		response.data.plan_code,
     		response.data.interval,
     		amount_val,
     		response.data.currency,
    	)
    	.fetch_one(&state.db)
    	.await
    	.map_err(|err| {
    		tracing::error!(error=%err,"Failed to insert plan");
    		SubscriptionError::Internal
    	})?;

    return Ok(Json(dto::SubscriptionPlan {
        id: plan.id,
        community_id: plan.community_id,
        name: plan.name,
        amount: plan.amount,
        currency: plan.currency,
        interval: plan.interval,
        is_active: plan.is_active,
        created_at: plan.created_at,
        updated_at: plan.updated_at,
    }));
}

pub async fn get_plan(
    State(state): State<Arc<AppState>>,
    Path(plan_id): Path<String>,
) -> Result<Json<SubscriptionPlan>, SubscriptionError> {
    let get_plan = sqlx::query_as!(
        SubscriptionPlan,
        r#"
		SELECT * FROM subscription.subscription_plans WHERE community_id = $1
		"#
        ,
        plan_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|err| {
        tracing::error!(error=%err,"Failed to fetch plans");
        SubscriptionError::Internal
    })?;
    if get_plan.is_none() {
        return Err(SubscriptionError::NotFound);
    }

    let Some(plan) = get_plan else {
        return Err(SubscriptionError::NotFound);
    };

    Ok(Json(plan))
}

pub async fn update_plan(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(community_id): Path<String>,
    // headers: axum::http::HeaderMap,
    Json(update_plan_dto): Json<UpdatePlanDto>,
) -> Result<impl IntoResponse, SubscriptionError> {
    // let secret = headers
    //     .get("x-internal-secret")
    //     .and_then(|v| v.to_str().ok())
    //     .ok_or(SubscriptionError::Forbidden)?;

    // if secret != state.config.internal_secret {
    //     return Err(SubscriptionError::Forbidden);
    // }

    let client = reqwest::Client::new();
    let owner_id = get_owner(
        &client,
        &community_id,
        &state.config.community_service_url,
        &state.config.internal_secret,
    )
    .await?;
    if owner_id != claims.sub {
        return Err(SubscriptionError::Forbidden);
    }

    let current_plan = sqlx::query_as!(
        SubscriptionPlan,
        r#"
            SELECT * FROM subscription.subscription_plans
            WHERE community_id = $1 AND is_active = TRUE
        "#,
        community_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|err| {
        tracing::error!(error=%err, "Failed to fetch current plan for community {}", community_id);
        SubscriptionError::Internal
    })?;

    let current_plan = current_plan.ok_or(SubscriptionError::NotFound)?;

    
    let mut needs_new_paystack_plan = false;

    // Clone DTO option fields upfront so they can be inspected multiple times
    // without triggering move errors.
    let dto_name = update_plan_dto.name.clone();
    let dto_price = update_plan_dto.price.clone();
    let dto_interval = update_plan_dto.interval.clone();
    let dto_currency = update_plan_dto.currency.clone();

    let new_name = dto_name
        .clone()
        .unwrap_or_else(|| current_plan.name.clone());

    let mut new_amount = dto_price.clone().unwrap_or(current_plan.clone().amount);
    let mut new_interval = dto_interval
        .clone()
        .unwrap_or_else(|| current_plan.interval.clone());
    let new_currency = dto_currency
        .clone()
        .unwrap_or_else(|| current_plan.currency.clone());

    // Validate price and detect Paystack-level change
    if let Some(price_update) = dto_price {
        if price_update < 0 {
            return Err(SubscriptionError::InvalidValue);
        }
        let base = price_update * 100;
        if base != current_plan.amount {
            needs_new_paystack_plan = true;
            new_amount = base;
        }
    }

    // Validate interval and detect Paystack-level change
    if let Some(ref interval_update) = dto_interval {
        if interval_update != "monthly" && interval_update != "yearly" {
            return Err(SubscriptionError::InvalidValue);
        }
        if *interval_update != current_plan.interval {
            needs_new_paystack_plan = true;
            new_interval = interval_update.clone();
        }
    }

    // Detect metadata-only changes (no redundant reassignment needed — new_name /
    // new_currency are already correct from the unwrap_or_else calls above).
    let name_changed = dto_name.as_ref().map_or(false, |n| n != &current_plan.name);
    let currency_changed = dto_currency
        .as_ref()
        .map_or(false, |c| c != &current_plan.currency);

    let mut new_paystack_plan_code = current_plan.paystack_plan_code.clone();

    if needs_new_paystack_plan {
        let paystack_plan_data = serde_json::json!({
            "name": format!("{} - {}", new_name, new_interval),
            "amount": new_amount,
            "interval": new_interval,
            "currency": new_currency,
        });

        let paystack_creation_url = format!("{}/plan", state.config.paystack_url);
        let paystack_response = client
            .post(&paystack_creation_url)
            .header(
                "Authorization",
                format!("Bearer {}", state.config.paystack_secret_key),
            )
            .json(&paystack_plan_data)
            .send()
            .await
            .map_err(|err| {
                tracing::error!(error=%err, "Failed to create new Paystack plan at {}", paystack_creation_url);
                SubscriptionError::Internal
            })?;

        if paystack_response.status() != reqwest::StatusCode::CREATED {
            let status = paystack_response.status();
            let error_body = paystack_response.text().await.unwrap_or_default();
            tracing::error!(
                "Failed to create new Paystack plan: status code {}, body: {}",
                status,
                error_body
            );
            return Err(SubscriptionError::Internal);
        }

        let paystack_response_body = paystack_response
            .json::<CreatePaystackPlanResponse>()
            .await
            .map_err(|e| {
                tracing::error!(error=%e, "Failed to parse Paystack response during plan creation");
                SubscriptionError::Internal
            })?;

        if !paystack_response_body.status {
            tracing::error!(
                "Paystack plan creation failed with status: {}, message: {}",
                paystack_response_body.status,
                paystack_response_body.message
            );
            return Err(SubscriptionError::Internal);
        }

        new_paystack_plan_code = paystack_response_body.data.plan_code;
    }

    let mut tx = state.db.begin().await.map_err(|err| {
        tracing::error!(error=%err, "Failed to begin transaction for plan update");
        SubscriptionError::Internal
    })?;

    let updated_plan_db_model: SubscriptionPlan;

    if needs_new_paystack_plan {
        sqlx::query!(
            r#"
                UPDATE subscription.subscription_plans
                SET is_active = FALSE, updated_at = NOW()
                WHERE id = $1
            "#,
            current_plan.id
        )
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!(error=%err, "Failed to deactivate old plan {} in transaction", current_plan.id);
            SubscriptionError::Internal
        })?;

        updated_plan_db_model = sqlx::query_as!(
            SubscriptionPlan,
            r#"
                INSERT INTO subscription.subscription_plans (
                    community_id, name, paystack_plan_code, interval, amount, currency, is_active
                )
                VALUES ($1, $2, $3, $4, $5, $6, TRUE)
                RETURNING *
            "#,
            community_id,
            new_name,
            new_paystack_plan_code,
            new_interval,
            new_amount,
            new_currency,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!(error=%err, "Failed to insert new plan in transaction");
            SubscriptionError::Internal
        })?;
    } else if name_changed || currency_changed {
        updated_plan_db_model = sqlx::query_as!(
            SubscriptionPlan,
            r#"
                UPDATE subscription.subscription_plans
                SET
                    name = $1,
                    currency = $2,
                    updated_at = NOW()
                WHERE id = $3
                RETURNING *
            "#,
            new_name,
            new_currency,
            current_plan.id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!(error=%err, "Failed to update plan metadata in transaction");
            SubscriptionError::Internal
        })?;
    } else {
        updated_plan_db_model = current_plan;
    }

    tx.commit().await.map_err(|err| {
        tracing::error!(error=%err, "Failed to commit transaction for plan update");
        SubscriptionError::Internal
    })?;

    Ok(Json(dto::SubscriptionPlan {
        id: updated_plan_db_model.id,
        community_id: updated_plan_db_model.community_id,
        name: updated_plan_db_model.name,
        amount: updated_plan_db_model.amount,
        currency: updated_plan_db_model.currency,
        interval: updated_plan_db_model.interval,
        is_active: updated_plan_db_model.is_active,
        created_at: updated_plan_db_model.created_at,
        updated_at: updated_plan_db_model.updated_at,
    }))
}

pub async fn delete_plan(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(community_id): Path<String>,
) -> Result<impl IntoResponse, SubscriptionError> {
    // let owner_id = get_owner(&client, &community_id, &state.config.community_service_url, &state.config.internal_secret).await?;
    let plan = sqlx::query!(
        r#"
            SELECT community_id FROM subscription.subscription_plans
            WHERE community_id = $1
        "#,
        community_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|err| {
        tracing::error!(error=%err, "Failed to fetch plan for deletion");
        SubscriptionError::Internal
    })?;
    let Some(plan) = plan else {
        return Err(SubscriptionError::NotFound);
    };

    let client = reqwest::Client::new();
    let owner_id = get_owner(
        &client,
        &plan.community_id,
        &state.config.community_service_url,
        &state.config.internal_secret,
    )
    .await?;

    if owner_id != claims.sub {
        return Err(SubscriptionError::Forbidden);
    }

    let mut tx = state.db.begin().await.map_err(|err| {
        tracing::error!(error=%err, "Failed to begin transaction for plan deletion");
        SubscriptionError::Internal
    })?;

    sqlx::query!(
        r#"
            DELETE FROM subscription.subscription_plans
            WHERE community_id = $1
        "#,
        community_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!(error=%err, "Failed to delete plan in transaction");
        SubscriptionError::Internal
    })?;

    tx.commit().await.map_err(|err| {
        tracing::error!(error=%err, "Failed to commit transaction for plan deletion");
        SubscriptionError::Internal
    })?;

    Ok(())
}
