use axum::Json;
use axum::extract::{Extension, Query, State};
use bigdecimal::{BigDecimal, ToPrimitive};
use sqlx::PgPool;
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
use super::model;
use crate::dto::{TransactionDto, WalletDto, WithdrawRequest, WithdrawalDto};
use crate::error::WalletError;
use crate::jwt::Claims;
use crate::state::AppState;

#[tracing::instrument(skip(state, claims, headers))]
pub async fn get_wallet(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    headers: axum::http::HeaderMap,
) -> Result<Json<WalletDto>, WalletError> {
    use tracing_opentelemetry::OpenTelemetrySpanExt;
    let parent_cx = opentelemetry::global::get_text_map_propagator(|propagator| {
        propagator.extract(&HeaderExtractor(&headers))
    });
    tracing::Span::current().set_parent(parent_cx);
    let wallet = sqlx::query!(
        "SELECT * FROM wallet.wallets WHERE owner_id = $1",
        claims.sub
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch wallet: {:?}", e);
        WalletError::Internal
    })?;

    let Some(wallet) = wallet else {
        return Err(WalletError::NotFound);
    };
    print!("{:?}", wallet);
    let balance = sqlx::query!(
        r#"
       		SELECT
        		COALESCE(SUM(CASE WHEN type = 'credit' THEN amount ELSE 0 END), 0) -
         		COALESCE(SUM(CASE WHEN type = 'debit' THEN amount ELSE 0 END), 0)
        	AS balance
        	FROM wallet.ledger_entries
        	WHERE wallet_id = $1
    "#,
        wallet.id
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to calculate wallet balance: {:?}", e);
        WalletError::Internal
    })?;

    let recent_transactions = sqlx::query!(
        r#"
        SELECT * FROM wallet.ledger_entries
        WHERE wallet_id = $1
        ORDER BY created_at DESC, id DESC
        LIMIT 5
        "#,
        wallet.id
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch recent transactions: {:?}", e);
        WalletError::Internal
    })?;

    let recent_tx_dtos = recent_transactions
        .into_iter()
        .map(|t| TransactionDto {
            id: t.id,
            wallet_id: t.wallet_id,
            type_: t.r#type,
            amount: t.amount,
            currency: t.currency,
            description: t.description,
            reference: t.reference,
            metadata: t.metadata,
            created_at: t.created_at,
        })
        .collect::<Vec<_>>();

    let response = WalletDto {
        id: wallet.id,
        owner_id: wallet.owner_id,
        currency: wallet.currency,
        created_at: wallet.created_at,
        balance: balance.balance,
        recent_transactions: recent_tx_dtos,
    };
    Ok(Json(response))
}
pub async fn get_transactions(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<crate::dto::CursorQuery>,
) -> Result<Json<crate::dto::PaginatedResponse<TransactionDto>>, WalletError> {
    let wallet = sqlx::query!(
        "SELECT * FROM wallet.wallets WHERE owner_id = $1",
        claims.sub
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch wallet: {:?}", e);
        WalletError::Internal
    })?;

    let Some(wallet) = wallet else {
        return Err(WalletError::NotFound);
    };

    let limit = query.limit.unwrap_or(20).clamp(1, 100);

    // Parse compound cursor (created_at|id)
    let (cursor_dt, cursor_id) = if let Some(c) = query.cursor {
        if let Some((dt_str, id_str)) = c.split_once('|') {
            let dt = dt_str.parse::<chrono::NaiveDateTime>().ok();
            (dt, Some(id_str.to_string()))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    let transactions = sqlx::query!(
        r#"
        SELECT * FROM wallet.ledger_entries
        WHERE wallet_id = $1
          AND (
            $2::timestamp IS NULL OR $3::text IS NULL OR
            created_at < $2 OR
            (created_at = $2 AND id < $3)
          )
        ORDER BY created_at DESC, id DESC
        LIMIT $4
        "#,
        wallet.id,
        cursor_dt,
        cursor_id,
        limit
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query ledger entries: {:?}", e);
        WalletError::Internal
    })?;

    let next_cursor = transactions
        .last()
        .map(|t| format!("{}|{}", t.created_at, t.id));

    let transaction_dtos = transactions
        .into_iter()
        .map(|t| TransactionDto {
            id: t.id,
            wallet_id: t.wallet_id,
            type_: t.r#type,
            amount: t.amount,
            currency: t.currency,
            description: t.description,
            reference: t.reference,
            metadata: t.metadata,
            created_at: t.created_at,
        })
        .collect::<Vec<_>>();

    Ok(Json(crate::dto::PaginatedResponse {
        data: transaction_dtos,
        next_cursor,
    }))
}

pub async fn get_withdrawals(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<crate::dto::CursorQuery>,
) -> Result<Json<crate::dto::PaginatedResponse<WithdrawalDto>>, WalletError> {
    let wallet = sqlx::query!(
        "SELECT * FROM wallet.wallets WHERE owner_id = $1",
        claims.sub
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch wallet: {:?}", e);
        WalletError::Internal
    })?;

    let Some(wallet) = wallet else {
        return Err(WalletError::NotFound);
    };

    let limit = query.limit.unwrap_or(20).clamp(1, 100);

    // Parse compound cursor (created_at|id)
    let (cursor_dt, cursor_id) = if let Some(c) = query.cursor {
        if let Some((dt_str, id_str)) = c.split_once('|') {
            let dt = dt_str.parse::<chrono::NaiveDateTime>().ok();
            (dt, Some(id_str.to_string()))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    let withdrawals = sqlx::query_as!(
        model::Withdrawal,
        r#"
        SELECT * FROM wallet.withdrawals
        WHERE wallet_id = $1
          AND (
            $2::timestamp IS NULL OR $3::text IS NULL OR
            created_at < $2 OR
            (created_at = $2 AND id < $3)
          )
        ORDER BY created_at DESC, id DESC
        LIMIT $4
        "#,
        wallet.id,
        cursor_dt,
        cursor_id,
        limit
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query withdrawals: {:?}", e);
        WalletError::Internal
    })?;

    let next_cursor = withdrawals
        .last()
        .map(|w| format!("{}|{}", w.created_at, w.id));

    let withdrawal_dtos = withdrawals
        .into_iter()
        .map(|w| WithdrawalDto {
            id: w.id.clone(),
            wallet_id: w.wallet_id,
            amount: w.amount,
            currency: w.currency,
            description: format!("Withdrawal to bank account: {}", w.account_name),
            reference: format!("withdrawal:{}", w.id),
            metadata: None,
            created_at: w.created_at,
            status: w.status,
            paystack_transfer_code: w.paystack_transfer_code,
        })
        .collect::<Vec<_>>();

    Ok(Json(crate::dto::PaginatedResponse {
        data: withdrawal_dtos,
        next_cursor,
    }))
}
// POST /wallet/withdraw
// body: { amount, bank_code, account_number, account_name }

// 1. extract user_id from JWT
// 2. fetch wallet for user
// 3. calculate current balance
// 4. if amount > balance → 400 insufficient funds
// 5. create Paystack transfer recipient:
//    POST paystack/transferrecipient
//    body: { type: "nuban", bank_code, account_number, name }
//    ← returns recipient_code
// 6. begin transaction
//    - insert withdrawal (status = pending)
//    - insert ledger entry (debit, amount)
//      reference: withdrawal:{withdrawal_id}
// 7. commit
// 8. initiate Paystack transfer:
//    POST paystack/transfer
//    body: { source: "balance", amount, recipient: recipient_code }
//    ← returns transfer_code
// 9. update withdrawal paystack_transfer_code
// 10. return withdrawal
//
pub async fn withdraw(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Json(body): Json<WithdrawRequest>,
) -> Result<Json<WithdrawalDto>, WalletError> {
    if claims.is_suspended() {
        return Err(WalletError::Forbidden);
    }
    let user_id = &claims.sub;

    // 1. Validate positive amount
    if body.amount <= BigDecimal::from(0) {
        return Err(WalletError::BadRequest(
            "Amount must be greater than zero".to_string(),
        ));
    }

    // 2. Widen precision verification (Fix D)
    let amount_kobo = (body.amount.clone() * BigDecimal::from(100))
        .to_i64()
        .ok_or_else(|| WalletError::BadRequest("Invalid amount format".to_string()))?;

    let check_bd = BigDecimal::from(amount_kobo) / BigDecimal::from(100);
    if check_bd != body.amount {
        return Err(WalletError::BadRequest(
            "Amount cannot have more than 2 decimal places".to_string(),
        ));
    }

    // 3. Widen name verification via server-side Paystack lookup (Fix C)
    let resolved = crate::paystack::resolve_account(
        &state.http_client,
        &state.config.paystack_url,
        &state.config.paystack_secret_key,
        &body.account_number,
        &body.bank_code,
    )
    .await
    .map_err(|err| {
        tracing::error!("Paystack account resolution failed: {}", err);
        WalletError::BadRequest(format!("Failed to verify bank account: {}", err))
    })?;

    // 4. Create Paystack transfer recipient
    let recipient_code = crate::paystack::create_transfer_recipient(
        &state.http_client,
        &state.config.paystack_url,
        &state.config.paystack_secret_key,
        &body.account_number,
        &body.bank_code,
        &resolved.account_name,
    )
    .await
    .map_err(|err| {
        tracing::error!("Paystack recipient creation failed: {}", err);
        WalletError::BadRequest(format!("Failed to create transfer recipient: {}", err))
    })?;

    // 5. Begin transaction for balance check & pessimistic row locking (Fix B)
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!("Failed to start database transaction: {:?}", e);
        WalletError::Internal
    })?;

    // Lock the wallet row to prevent concurrent double-spending
    let wallet = sqlx::query!(
        "SELECT * FROM wallet.wallets WHERE owner_id = $1 FOR UPDATE",
        user_id
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("Database error locking wallet: {:?}", e);
        WalletError::Internal
    })?;

    let Some(wallet) = wallet else {
        let _ = tx.rollback().await;
        return Err(WalletError::NotFound);
    };

    // Calculate current balance inside the locked transaction
    let balance_record = match sqlx::query!(
        r#"
       		SELECT
        		COALESCE(SUM(CASE WHEN type = 'credit' THEN amount ELSE 0 END), 0) -
         		COALESCE(SUM(CASE WHEN type = 'debit' THEN amount ELSE 0 END), 0)
        	AS balance
        	FROM wallet.ledger_entries
        	WHERE wallet_id = $1
        "#,
        wallet.id
    )
    .fetch_one(&mut *tx)
    .await
    { 
        Ok(entry) => entry,
        Err(e) => {
            tracing::error!("Database error calculating balance: {:?}", e);
            let _ = tx.rollback().await;
            return Err(WalletError::Internal);
        }
    };

    let current_balance = balance_record.balance.unwrap_or_default();

    if body.amount > current_balance {
        let _ = tx.rollback().await;
        return Err(WalletError::BadRequest("Insufficient funds".to_string()));
    }

    let withdrawal_id = cuid::cuid2();

    // Insert pending withdrawal record
    if let Err(e) = sqlx::query!(
        r#"
        INSERT INTO wallet.withdrawals (
            id, wallet_id, amount, currency, status, bank_code, account_number, account_name, paystack_recipient_code
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
        withdrawal_id,
        wallet.id,
        body.amount,
        wallet.currency,
        "pending",
        body.bank_code,
        body.account_number,
        resolved.account_name,
        recipient_code
    )
    .execute(&mut *tx)
    .await {
        tracing::error!("Failed to insert withdrawal: {:?}", e);
        let _ = tx.rollback().await;
        return Err(WalletError::Internal);
    }

    // Insert debit ledger entry
    let ledger_id = cuid::cuid2();
    let description = format!("Withdrawal to bank account: {}", resolved.account_name);
    let reference = format!("withdrawal:{}", withdrawal_id);

    if let Err(e) = sqlx::query!(
        r#"
        INSERT INTO wallet.ledger_entries (
            id, wallet_id, type, amount, currency, description, reference
        ) VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
        ledger_id,
        wallet.id,
        "debit",
        body.amount,
        wallet.currency,
        description,
        reference
    )
    .execute(&mut *tx)
    .await
    {
        tracing::error!("Failed to insert ledger entry: {:?}", e);
        let _ = tx.rollback().await;
        return Err(WalletError::Internal);
    }

    // Commit transaction to finalize the debit and release row lock before HTTP call
    if let Err(e) = tx.commit().await {
        tracing::error!("Failed to commit database transaction: {:?}", e);
        return Err(WalletError::Internal);
    }

    // 6. Initiate Paystack transfer outside of DB transaction
    let transfer_res = crate::paystack::initiate_transfer(
        &state.http_client,
        &state.config.paystack_url,
        &state.config.paystack_secret_key,
        amount_kobo,
        &recipient_code,
    )
    .await;

    let transfer_data = match transfer_res {
        Ok(data) => data,
        Err(err) => {
            tracing::error!("Paystack transfer initiation failed: {}", err);

            // Reversal transaction: mark failed and credit back the wallet
            let mut rev_tx = state.db.begin().await.map_err(|e| {
                tracing::error!("Failed to start database transaction for reversal: {:?}", e);
                WalletError::Internal
            })?;

            let _ = sqlx::query!(
                "UPDATE wallet.withdrawals SET status = 'failed', failure_reason = $1, updated_at = now() WHERE id = $2",
                err,
                withdrawal_id
            )
            .execute(&mut *rev_tx)
            .await;

            let rev_ledger_id = cuid::cuid1().unwrap_or_default();
            let rev_reference = format!("withdrawal_failed:{}", withdrawal_id);
            let rev_description =
                format!("Reversal: failed withdrawal to {}", resolved.account_name);

            let _ = sqlx::query!(
                r#"
                INSERT INTO wallet.ledger_entries (
                    id, wallet_id, type, amount, currency, description, reference
                ) VALUES ($1, $2, 'credit', $3, $4, $5, $6)
                "#,
                rev_ledger_id,
                wallet.id,
                body.amount,
                wallet.currency,
                rev_description,
                rev_reference
            )
            .execute(&mut *rev_tx)
            .await;

            let _ = rev_tx.commit().await;

            return Err(WalletError::BadRequest(format!(
                "Paystack transfer failed: {}",
                err
            )));
        }
    };

    // 7. Update withdrawal to processing
    sqlx::query!(
        r#"
        UPDATE wallet.withdrawals
        SET paystack_transfer_code = $1, status = $2, updated_at = now()
        WHERE id = $3
        "#,
        transfer_data.transfer_code,
        "processing",
        withdrawal_id
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to update withdrawal status: {:?}", e);
        WalletError::Internal
    })?;

    // 8. Return withdrawal DTO
    let withdrawal_record = sqlx::query!(
        "SELECT * FROM wallet.withdrawals WHERE id = $1",
        withdrawal_id
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch final withdrawal record: {:?}", e);
        WalletError::Internal
    })?;

    let reference = format!("withdrawal:{}", withdrawal_record.id);
    let response_dto = WithdrawalDto {
        id: withdrawal_record.id,
        wallet_id: withdrawal_record.wallet_id,
        amount: withdrawal_record.amount,
        currency: withdrawal_record.currency,
        description: format!(
            "Withdrawal to bank account: {}",
            withdrawal_record.account_name
        ),
        reference,
        metadata: None,
        created_at: withdrawal_record.created_at,
        status: withdrawal_record.status,
        paystack_transfer_code: withdrawal_record.paystack_transfer_code,
    };

    Ok(Json(response_dto))
}

#[derive(serde::Deserialize)]
pub struct VerifyAccountQuery {
    pub account_number: String,
    pub bank_code: String,
}

pub async fn verify_account(
    State(state): State<Arc<AppState>>,
    Extension(_claims): Extension<Claims>,
    Query(query): Query<VerifyAccountQuery>,
) -> Result<Json<crate::paystack::PaystackResolveData>, WalletError> {
    if query.account_number.trim().is_empty() || query.bank_code.trim().is_empty() {
        return Err(WalletError::BadRequest(
            "Missing account_number or bank_code".to_string(),
        ));
    }

    let resolved = crate::paystack::resolve_account(
        &state.http_client,
        &state.config.paystack_url,
        &state.config.paystack_secret_key,
        &query.account_number,
        &query.bank_code,
    )
    .await
    .map_err(|err| {
        tracing::error!("Paystack account resolution failed: {}", err);
        WalletError::BadRequest(err)
    })?;

    Ok(Json(resolved))
}

static BANKS_CACHE: once_cell::sync::Lazy<
    tokio::sync::RwLock<
        Option<(
            chrono::DateTime<chrono::Utc>,
            Vec<crate::paystack::PaystackBank>,
        )>,
    >,
> = once_cell::sync::Lazy::new(|| tokio::sync::RwLock::new(None));

pub async fn get_banks(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<crate::paystack::PaystackBank>>, WalletError> {
    // 1. Try reading from cache
    {
        let cache = BANKS_CACHE.read().await;
        if let Some((cached_at, banks)) = &*cache {
            if chrono::Utc::now()
                .signed_duration_since(*cached_at)
                .num_hours()
                < 24
            {
                return Ok(Json(banks.clone()));
            }
        }
    }

    // 2. Fetch from Paystack
    let banks = crate::paystack::list_banks(
        &state.http_client,
        &state.config.paystack_url,
        &state.config.paystack_secret_key,
    )
    .await
    .map_err(|err| {
        tracing::error!("Failed to fetch banks from Paystack: {}", err);
        WalletError::Internal
    })?;

    // 3. Update cache
    let mut cache = BANKS_CACHE.write().await;
    *cache = Some((chrono::Utc::now(), banks.clone()));

    Ok(Json(banks))
}
