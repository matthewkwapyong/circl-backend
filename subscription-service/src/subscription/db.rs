// use crate::plans::model::{SubscriptionPlan};
use crate::subscription::model::{Subscription,SubscriptionPlan};
use crate::{
    error::SubscriptionError,
};
use sqlx;
use sqlx::PgPool;

pub async fn get_community_plan(
    pool: &PgPool,
    community_id: &str,
) -> Result<Option<SubscriptionPlan>, SubscriptionError> {
    let get_plan = sqlx::query_as!(
        SubscriptionPlan,
        r#"
        	SELECT * FROM subscription.subscription_plans WHERE community_id = $1
        "#,
        community_id
    )
    .fetch_optional(pool)
    .await
    .map_err(|err| {
        tracing::error!(error=%err,"Failed to fetch plans");
        SubscriptionError::Internal
    })?;
    Ok(get_plan)
}

pub async fn check_if_user_is_subscribed(
    pool: &PgPool,
    community_id: &str,
    user_id: &str,
    plan_id: &str,
) -> Result<Option<Subscription>, SubscriptionError> {
    let get_plan = sqlx::query_as!(
        Subscription,
        r#"
        	SELECT * FROM subscription.subscriptions WHERE community_id = $1 AND user_id = $2 AND plan_id = $3 AND status = 'active'
        "#,
        community_id,
        user_id,
        plan_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|err| {
        tracing::error!(error=%err,"Failed to fetch plans");
        SubscriptionError::Internal
    })?;
    Ok(get_plan)
}

pub async fn create_pending_subscription(
    pool: &PgPool,
    community_id: &str,
    user_id: &str,
    plan_id: &str,
    paystack_customer_code: &str,
) -> Result<Subscription, SubscriptionError> {
    let subscription = sqlx::query_as!(
        Subscription,
        r#"
        	INSERT INTO subscription.subscriptions (community_id, user_id, plan_id, paystack_customer_code, status)
        	VALUES ($1, $2, $3, $4, 'pending')
        	RETURNING *
        "#,
        community_id,
        user_id,
        plan_id,
        paystack_customer_code,
    )
    .fetch_one(pool)
    .await
    .map_err(|err| {
        tracing::error!(error=%err,"Failed to create subscription");
        SubscriptionError::Internal
    })?;
    Ok(subscription)
}