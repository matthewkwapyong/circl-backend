use crate::error::SubscriptionError;
use crate::shared::dto::TransactionResponseData;
use crate::subscription::db;
use crate::subscription::dto::IntitiateTransaction;
use crate::subscription::model::{PaystackCustomerData, Subscription};
use crate::{AppState, shared::Claims};
use crate::{paystack, shared as subscription_shared};
use axum::{
    Extension, Json,
    extract::{Path, State},
};
use shared;

use std::sync::Arc;

struct HeaderExtractor<'a>(&'a axum::http::HeaderMap);
impl<'a> opentelemetry::propagation::Extractor for HeaderExtractor<'a> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|v| v.to_str().ok())
    }
    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(|k| k.as_str()).collect()
    }
}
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

#[tracing::instrument(skip(state, claims, headers, body))]
pub async fn initiate_subscription(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    headers: axum::http::HeaderMap,
    Json(body): Json<IntitiateTransaction>,
) -> Result<Json<TransactionResponseData>, SubscriptionError> {
    use tracing_opentelemetry::OpenTelemetrySpanExt;
    let parent_cx = opentelemetry::global::get_text_map_propagator(|propagator| {
        propagator.extract(&HeaderExtractor(&headers))
    });
    tracing::Span::current().set_parent(parent_cx);
    let IntitiateTransaction { community_id } = body;
    if claims.is_suspended() {
        return Err(SubscriptionError::Forbidden);
    }
    let client = reqwest::Client::new();

    // 1. Fetch or create Paystack customer data directly on state.db (no tx open)
    let customer = sqlx::query_as!(
        PaystackCustomerData,
        "SELECT * FROM subscription.customers WHERE user_id = $1",
        &claims.sub
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|err| {
        tracing::error!(error=%err,"Failed to fetch customer");
        SubscriptionError::Internal
    })?;

    let customer = if let Some(customer) = customer {
        customer
    } else {
        let customer = paystack::client::PaystackClient::create_paystack_customer(
            client.clone(),
            &state.config.paystack_secret_key,
            &claims.sub.clone(),
            &state.config.auth_service_url.clone(),
            &state.config.internal_secret.clone(),
        )
        .await
        .map_err(|err| {
            tracing::error!(error=%err,"Failed to create paystack customer");
            SubscriptionError::Internal
        })?;
        
        let customer = sqlx::query_as!(
            PaystackCustomerData,
            "INSERT INTO subscription.customers (user_id, paystack_customer_id, paystack_customer_code)
             VALUES ($1, $2, $3) RETURNING *",
            &claims.sub,
            &format!("{}", customer.data.id),
            customer.data.customer_code
        )
        .fetch_one(&state.db)
        .await
        .map_err(|err| {
            tracing::error!(error=%err,"Failed to save customer");
            SubscriptionError::Internal
        })?;
        customer
    };

    // 2. Fetch community plan
    let get_plan = db::get_community_plan(&state.db, &community_id).await?;

    let Some(plan) = get_plan else {
        return Err(SubscriptionError::NotFound);
    };
    if plan.is_active == false {
        return Err(SubscriptionError::Forbidden);
    }

    // 3. Check existing subscription
    let check_subscription =
        db::check_if_user_is_subscribed(&state.db, &community_id, &claims.sub, &plan.id).await?;

    if let Some(sub) = check_subscription {
        if sub.status == "active" {
            return Err(SubscriptionError::Forbidden);
        } else if sub.status == "pending" {
            let user = subscription_shared::get_user_auth_service(
                &client,
                &state.config.auth_service_url,
                &state.config.internal_secret,
                &claims.sub,
            )
            .await?;

            let body = subscription_shared::dto::InitializeTransactionDto {
                email: user.email.clone(),
                amount: plan.amount.clone() * 100,
                plan: plan.paystack_plan_code.clone(),
                metadata: subscription_shared::dto::TransactionMetadata {
                    user_id: claims.sub.clone(),
                    community_id: community_id.clone(),
                    interval: plan.interval.clone(),
                },
            };
            let transaction = paystack::client::PaystackClient::initialize_subscription_payment(
                &client,
                state.config.paystack_secret_key.clone(),
                body,
            )
            .await?;
            if !transaction.status {
                return Err(SubscriptionError::Internal);
            }
            // update invoice with new reference
            sqlx::query!(
                "UPDATE subscription.invoices
                 SET paystack_reference = $1
                 WHERE subscription_id = $2
                 AND status = 'pending'",
                transaction.data.reference,
                sub.id,
            )
            .execute(&state.db)
            .await
            .map_err(|err| {
                tracing::error!(error=%err,"Failed to update customer subscription invoice");
                SubscriptionError::Internal
            })?;
            return Ok(Json(transaction.data));
        }
    };

    // 4. Retrieve user & initialize transaction
    let user = subscription_shared::get_user_auth_service(
        &client,
        &state.config.auth_service_url,
        &state.config.internal_secret,
        &claims.sub,
    )
    .await?;

    let body = subscription_shared::dto::InitializeTransactionDto {
        email: user.email.clone(),
        amount: plan.amount.clone() * 100,
        plan: plan.paystack_plan_code.clone(),
        metadata: subscription_shared::dto::TransactionMetadata {
            user_id: claims.sub.clone(),
            community_id: community_id.clone(),
            interval: plan.interval.clone(),
        },
    };
    let transaction = paystack::client::PaystackClient::initialize_subscription_payment(
        &client,
        state.config.paystack_secret_key.clone(),
        body,
    )
    .await?;
    if !transaction.status {
        return Err(SubscriptionError::Internal);
    }
    let now = chrono::Utc::now().naive_utc();

    // 5. Open short DB transaction to save subscription and invoices (Fix 10)
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| SubscriptionError::Internal)?;

    let exists = sqlx::query_as!(
        Subscription,
        "SELECT * FROM subscription.subscriptions WHERE user_id = $1 AND community_id = $2",
        &claims.sub,
        &community_id,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!(error=%err,"Failed to check if customer subscription exists");
        SubscriptionError::Internal
    })?;

    let mut sub;
    if exists.is_some() {
    	let ex = exists.unwrap();
        sqlx::query_as!(
            Subscription,
            "UPDATE subscription.subscriptions SET status = 'pending', plan_id=$2 WHERE id = $1",
            ex.id,
            &plan.id,
        )
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            tracing::error!(error=%err,"Failed to update customer subscription status");
            SubscriptionError::Internal
        })?;
        sub = ex;
    } else {
        sub = sqlx::query_as!(
            Subscription,
            "INSERT INTO subscription.subscriptions (id,user_id,community_id,plan_id,interval,status,paystack_customer_code)
    	VALUES ($1, $2, $3, $4, $5, $6, $7)
    	RETURNING *
    	",
    	cuid::cuid2(),
        &claims.sub,
        &community_id,
        &plan.id,
        "month",
        "pending",
        &customer.paystack_customer_code,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        tracing::error!(error=%err,"Failed to save customer subscription");
        SubscriptionError::Internal
    })?;
    }

    sqlx::query!(
        r#"
        INSERT INTO subscription.invoices (id, subscription_id, amount, status, paystack_reference, paid_at)
        VALUES ($1, $2, $3, 'pending', $4, $5)
        "#,
        cuid::cuid2(),
        sub.id,
        plan.amount,
        transaction.data.reference,
        now
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| SubscriptionError::Internal)?;

    tx.commit().await.map_err(|_| SubscriptionError::Internal)?;
    Ok(Json(transaction.data))
}

#[derive(serde::Serialize, sqlx::FromRow)]
pub struct MySubscriptionDto {
    pub id: String,
    pub community_id: String,
    pub plan_id: String,
    pub status: String,
    pub interval: String,
    pub created_at: chrono::NaiveDateTime,
    pub current_period_end: Option<chrono::NaiveDateTime>,
    // Plan details
    pub plan_name: String,
    pub amount: bigdecimal::BigDecimal,
    pub currency: String,
}

pub async fn get_my_subscriptions(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Vec<MySubscriptionDto>>, SubscriptionError> {
    let page = query
        .get("page")
        .and_then(|p| p.parse::<i64>().ok())
        .unwrap_or(1);
    let limit = query
        .get("limit")
        .and_then(|l| l.parse::<i64>().ok())
        .unwrap_or(20);
    let offset = (page - 1) * limit;

    let subs = sqlx::query_as!(
        MySubscriptionDto,
        r#"
        SELECT
            s.id, s.community_id, s.plan_id, s.status, s.interval, s.created_at, s.current_period_end,
            p.name as plan_name, p.amount, p.currency
        FROM subscription.subscriptions s
        JOIN subscription.subscription_plans p ON s.plan_id = p.id
        WHERE s.user_id = $1
        ORDER BY s.created_at DESC
        LIMIT $2 OFFSET $3
        "#,
        claims.sub,
        limit,
        offset
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to fetch user subscriptions");
        SubscriptionError::Internal
    })?;

    Ok(Json(subs))
}

#[derive(serde::Serialize)]
pub struct CheckAccessResponse {
    pub has_access: bool,
}

pub async fn check_member_access(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(community_id): Path<String>,
) -> Result<Json<CheckAccessResponse>, SubscriptionError> {
    let record = sqlx::query!(
        r#"
        SELECT has_access, expires_at
        FROM subscription.member_access
        WHERE user_id = $1 AND community_id = $2
        "#,
        claims.sub,
        community_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to fetch member access");
        SubscriptionError::Internal
    })?;

    let has_access = match record {
        None => false,
        Some(row) => {
            if !row.has_access {
                false
            } else {
                match row.expires_at {
                    None => true,
                    Some(expires_at) => expires_at >= chrono::Utc::now().naive_utc(),
                }
            }
        }
    };

    Ok(Json(CheckAccessResponse { has_access }))
}

pub async fn cancel_subscription(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(subscription_id): Path<String>,
) -> Result<Json<Subscription>, SubscriptionError> {
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| SubscriptionError::Internal)?;

    let sub = sqlx::query_as!(
        Subscription,
        "SELECT * FROM subscription.subscriptions WHERE id = $1",
        subscription_id
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to fetch subscription");
        SubscriptionError::Internal
    })?
    .ok_or(SubscriptionError::NotFound)?;

    if sub.user_id != claims.sub {
        return Err(SubscriptionError::Forbidden);
    }

    if sub.status != "active" {
        return Err(SubscriptionError::Conflict);
    }

    let (Some(code), Some(token)) = (
        sub.paystack_subscription_code.clone(),
        sub.paystack_email_token.clone(),
    ) else {
        tracing::error!(
            "Cannot cancel subscription {}: missing paystack codes",
            sub.id
        );
        return Err(SubscriptionError::Internal);
    };

    let client = reqwest::Client::new();
    paystack::client::PaystackClient::disable_subscription(
        client,
        &state.config.paystack_secret_key,
        code,
        token,
    )
    .await?;


    let updated_sub = sqlx::query_as!(
        Subscription,
        r#"
        UPDATE subscription.subscriptions
        SET status = 'cancelled', cancelled_at = now(), updated_at = now()
        WHERE id = $1
        RETURNING *
        "#,
        sub.id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to update subscription");
        SubscriptionError::Internal
    })?;

    sqlx::query!(
        "UPDATE subscription.member_access SET has_access = false
         WHERE user_id = $1 AND community_id = $2",
        sub.user_id,
        sub.community_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to revoke member access on cancel");
        SubscriptionError::Internal
    })?;

    tx.commit().await.map_err(|_| SubscriptionError::Internal)?;

    let http = reqwest::Client::new();
    let user = subscription_shared::get_user_auth_service(
        &http,
        &state.config.auth_service_url,
        &state.config.internal_secret,
        &claims.sub,
    )
    .await
    .unwrap_or(subscription_shared::InternalUserDto {
        id: claims.sub.clone(),
        username: None,
        email: "".to_string(),
    });
    let community = subscription_shared::get_community(
        &http,
        &state.config.community_service_url,
        &state.config.internal_secret,
        &sub.community_id,
    )
    .await
    .unwrap_or(subscription_shared::InternalCommunityDto {
        id: sub.community_id.clone(),
        name: "".to_string(),
        slug: "".to_string(),
        owner_id: "".to_string(),
    });

    let event = shared::events::AppEvent::SubscriptionCancelled {
        event_id: cuid::cuid2(),
        user_id: claims.sub.clone(),
        email: user.email,
        community_id: sub.community_id,
        community_name: community.name,
        access_until: updated_sub
            .current_period_end
            .map(|dt| dt.to_string())
            .unwrap_or_default(),
    };

    state
        .amqp
        .basic_publish(
            "app.events",
            "subscription.cancelled",
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&event).unwrap().as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2),
        )
        .await
        .map_err(|e| {
            tracing::error!(error=%e, "Failed to publish subscription.cancelled");
            SubscriptionError::Internal
        })?;

    Ok(Json(updated_sub))
}

#[derive(serde::Deserialize)]
pub struct ActiveSubscriptionQuery {
    pub user_id: String,
    pub community_id: String,
}

pub async fn get_active_subscription_internal(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    axum::extract::Query(query): axum::extract::Query<ActiveSubscriptionQuery>,
) -> Result<Json<Option<Subscription>>, SubscriptionError> {
    let secret = headers
        .get("x-internal-secret")
        .and_then(|v| v.to_str().ok())
        .ok_or(SubscriptionError::Forbidden)?;

    if secret != state.config.internal_secret {
        return Err(SubscriptionError::Forbidden);
    }

    let sub = sqlx::query_as!(
        Subscription,
        r#"
        SELECT * FROM subscription.subscriptions
        WHERE user_id = $1 AND community_id = $2 AND status = 'active'
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        query.user_id,
        query.community_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to fetch active subscription");
        SubscriptionError::Internal
    })?;

    Ok(Json(sub))
}

#[derive(serde::Deserialize)]
pub struct CancelSubscriptionPayload {
    pub user_id: String,
    pub community_id: String,
}

pub async fn cancel_subscription_internal(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(payload): Json<CancelSubscriptionPayload>,
) -> Result<Json<Subscription>, SubscriptionError> {
    let secret = headers
        .get("x-internal-secret")
        .and_then(|v| v.to_str().ok())
        .ok_or(SubscriptionError::Forbidden)?;

    if secret != state.config.internal_secret {
        return Err(SubscriptionError::Forbidden);
    }

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| SubscriptionError::Internal)?;

    let sub = sqlx::query_as!(
        Subscription,
        "SELECT * FROM subscription.subscriptions WHERE user_id = $1 AND community_id = $2 AND status = 'active' ORDER BY created_at DESC LIMIT 1",
        payload.user_id,
        payload.community_id
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to fetch subscription");
        SubscriptionError::Internal
    })?
    .ok_or(SubscriptionError::NotFound)?;

    let (Some(code), Some(token)) = (
        sub.paystack_subscription_code.clone(),
        sub.paystack_email_token.clone(),
    ) else {
        tracing::error!(
            "Cannot cancel subscription {}: missing paystack codes",
            sub.id
        );
        return Err(SubscriptionError::Internal);
    };

    let client = reqwest::Client::new();
    paystack::client::PaystackClient::disable_subscription(
        client,
        &state.config.paystack_secret_key,
        code,
        token,
    )
    .await?;


    let updated_sub = sqlx::query_as!(
        Subscription,
        r#"
        UPDATE subscription.subscriptions
        SET status = 'cancelled', cancelled_at = now(), updated_at = now()
        WHERE id = $1
        RETURNING *
        "#,
        sub.id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to update subscription");
        SubscriptionError::Internal
    })?;

    sqlx::query!(
        "UPDATE subscription.member_access SET has_access = false
         WHERE user_id = $1 AND community_id = $2",
        payload.user_id,
        payload.community_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to revoke member access on cancel");
        SubscriptionError::Internal
    })?;

    tx.commit().await.map_err(|_| SubscriptionError::Internal)?;

    let http = reqwest::Client::new();
    let user = subscription_shared::get_user_auth_service(
        &http,
        &state.config.auth_service_url,
        &state.config.internal_secret,
        &payload.user_id,
    )
    .await
    .unwrap_or(subscription_shared::InternalUserDto {
        id: payload.user_id.clone(),
        username: None,
        email: "".to_string(),
    });
    let community = subscription_shared::get_community(
        &http,
        &state.config.community_service_url,
        &state.config.internal_secret,
        &sub.community_id,
    )
    .await
    .unwrap_or(subscription_shared::InternalCommunityDto {
        id: sub.community_id.clone(),
        name: "".to_string(),
        slug: "".to_string(),
        owner_id: "".to_string(),
    });

    let event = shared::events::AppEvent::SubscriptionCancelled {
        event_id: cuid::cuid2(),
        user_id: payload.user_id.clone(),
        email: user.email,
        community_id: sub.community_id,
        community_name: community.name,
        access_until: updated_sub
            .current_period_end
            .map(|dt| dt.to_string())
            .unwrap_or_default(),
    };

    state
        .amqp
        .basic_publish(
            "app.events",
            "subscription.cancelled",
            lapin::options::BasicPublishOptions::default(),
            serde_json::to_vec(&event).unwrap().as_ref(),
            lapin::BasicProperties::default()
                .with_content_type("application/json".into())
                .with_delivery_mode(2),
        )
        .await
        .map_err(|e| {
            tracing::error!(error=%e, "Failed to publish subscription.cancelled");
            SubscriptionError::Internal
        })?;

    Ok(Json(updated_sub))
}

pub async fn verify_payment_status(
    State(state): State<Arc<AppState>>,
    Path(reference): Path<String>,
) -> Result<Json<serde_json::Value>, SubscriptionError> {
    let invoice = sqlx::query!(
        "SELECT status FROM subscription.invoices WHERE paystack_reference = $1",
        reference
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!(error=%e, "Failed to query invoice status");
        SubscriptionError::Internal
    })?;

    let status = match invoice {
        Some(inv) => inv.status,
        None => "not_found".to_string(),
    };

    Ok(Json(serde_json::json!({ "status": status })))
}

