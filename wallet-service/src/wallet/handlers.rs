use axum::Json;
use axum::extract::{Extension, Query, State};
use bigdecimal::{BigDecimal, ToPrimitive};
use sqlx::PgPool;
use std::sync::Arc;

use super::model;
use crate::dto::{TransactionDto, WalletDto, WithdrawRequest, WithdrawalDto};
use crate::error::WalletError;
use crate::jwt::Claims;
use crate::state::AppState;

pub async fn get_wallet(
    State(state): State<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<WalletDto>, WalletError> {
	println!("\n\n\n\n\n\n\n\n GET WALLET TOUCHED");
    let wallet = sqlx::query!(
        "SELECT * FROM wallet.wallets WHERE owner_id = $1",
        claims.sub
    )
    .fetch_optional(&state.db)
    .await
    .unwrap();

    let Some(wallet) = wallet else {
        return Err(WalletError::NotFound);
    };
    print!("{:?}",wallet);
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
    .unwrap();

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
    .unwrap();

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
    .unwrap();

    let Some(wallet) = wallet else {
        return Err(WalletError::NotFound);
    };

    let limit = query.limit.unwrap_or(20).clamp(1, 100);
    let cursor_dt = if let Some(c) = query.cursor {
    	let a = c
        .parse::<chrono::NaiveDateTime>()
        .unwrap_or_else(|_| chrono::Utc::now().naive_utc());
    	Some(a)
    }else {
    	None
    };

    let transactions = sqlx::query!(
        r#"
        SELECT * FROM wallet.ledger_entries
        WHERE wallet_id = $1
          AND ($2::timestamp IS NULL OR created_at < $2)
        ORDER BY created_at DESC, id DESC
        LIMIT $3
        "#,
        wallet.id,
        cursor_dt, // This is now an Option<NaiveDateTime>
        limit
    )
    .fetch_all(&state.db)
    .await
    .unwrap();

    // let transactions = if let Some(cursor_str) = query.cursor {
    //     sqlx::query!(
    //         r#"
    //         SELECT * FROM wallet.ledger_entries
    //         WHERE wallet_id = $1 AND created_at < $2
    //         ORDER BY created_at DESC, id DESC
    //         LIMIT $3
    //         "#,
    //         wallet.id,
    //         cursor_dt,
    //         limit
    //     )
    //     .fetch_all(&state.db)
    //     .await
    //     .unwrap()
    // } else {
    //     sqlx::query!(
    //         r#"
    //         SELECT * FROM wallet.ledger_entries
    //         WHERE wallet_id = $1
    //         ORDER BY created_at DESC, id DESC
    //         LIMIT $2
    //         "#,
    //         wallet.id,
    //         limit
    //     )
    //     .fetch_all(&state.db)
    //     .await
    //     .unwrap()
    // };

    let next_cursor = transactions.last().map(|t| t.created_at.to_string());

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
    .unwrap();

    let Some(wallet) = wallet else {
        return Err(WalletError::NotFound);
    };

    let limit = query.limit.unwrap_or(20).clamp(1, 100);

    let withdrawals = if let Some(cursor_str) = query.cursor {
        let cursor_dt = cursor_str
            .parse::<chrono::NaiveDateTime>()
            .unwrap_or_else(|_| chrono::Utc::now().naive_utc());
        sqlx::query_as!(
            model::Withdrawal,
            r#"
            SELECT * FROM wallet.withdrawals
            WHERE wallet_id = $1 AND created_at < $2
            ORDER BY created_at DESC, id DESC
            LIMIT $3
            "#,
            wallet.id,
            cursor_dt,
            limit
        )
        .fetch_all(&state.db)
        .await
        .unwrap()
    } else {
        sqlx::query_as!(
            model::Withdrawal,
            r#"
            SELECT * FROM wallet.withdrawals
            WHERE wallet_id = $1
            ORDER BY created_at DESC, id DESC
            LIMIT $2
            "#,
            wallet.id,
            limit
        )
        .fetch_all(&state.db)
        .await
        .unwrap()
    };

    let next_cursor = withdrawals.last().map(|t| t.created_at.to_string());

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
    // 1. extract user_id from JWT (claims.sub)
    let user_id = &claims.sub;

    // 2. fetch wallet for user
    let wallet = sqlx::query!("SELECT * FROM wallet.wallets WHERE owner_id = $1", user_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("Database error fetching wallet: {:?}", e);
            WalletError::Internal
        })?;

    let Some(wallet) = wallet else {
        return Err(WalletError::NotFound);
    };

    // 3. calculate current balance
    let balance_record = sqlx::query!(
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
        tracing::error!("Database error calculating balance: {:?}", e);
        WalletError::Internal
    })?;

    let current_balance = balance_record.balance.unwrap_or_default();

    // 4. if amount > balance → 400 insufficient funds
    if body.amount <= BigDecimal::from(0) {
        return Err(WalletError::BadRequest(
            "Amount must be greater than zero".to_string(),
        ));
    }

    if body.amount > current_balance {
        return Err(WalletError::BadRequest("Insufficient funds".to_string()));
    }

    // 5. create Paystack transfer recipient
    let recipient_code = crate::paystack::create_transfer_recipient(
        &state.http_client,
        &state.config.paystack_url,
        &state.config.paystack_secret_key,
        &body.account_number,
        &body.bank_code,
        &body.account_name,
    )
    .await
    .map_err(|err| {
        tracing::error!("Paystack recipient creation failed: {}", err);
        WalletError::BadRequest(format!("Failed to create transfer recipient: {}", err))
    })?;

    // 6. begin transaction
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!("Failed to start database transaction: {:?}", e);
        WalletError::Internal
    })?;

    let withdrawal_id = cuid::cuid1().map_err(|e| {
        tracing::error!("Failed to generate CUID for withdrawal: {:?}", e);
        WalletError::Internal
    })?;

    // insert withdrawal (status = pending)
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
        body.account_name,
        recipient_code
    )
    .execute(&mut *tx)
    .await {
        tracing::error!("Failed to insert withdrawal: {:?}", e);
        let _ = tx.rollback().await;
        return Err(WalletError::Internal);
    }

    // insert ledger entry (debit, amount)
    let ledger_id = cuid::cuid1().map_err(|e| {
        tracing::error!("Failed to generate CUID for ledger: {:?}", e);
        WalletError::Internal
    })?;
    let description = format!("Withdrawal to bank account: {}", body.account_name);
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

    // 7. commit
    if let Err(e) = tx.commit().await {
        tracing::error!("Failed to commit database transaction: {:?}", e);
        return Err(WalletError::Internal);
    }

    // 8. initiate Paystack transfer
    let amount_kobo = (body.amount.clone() * BigDecimal::from(100))
        .to_i64()
        .ok_or_else(|| WalletError::BadRequest("Invalid amount format".to_string()))?;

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
            // Update status to failed
            let _ = sqlx::query!(
                "UPDATE wallet.withdrawals SET status = 'failed', failure_reason = $1, updated_at = now() WHERE id = $2",
                err,
                withdrawal_id
            )
            .execute(&state.db)
            .await;

            return Err(WalletError::BadRequest(format!(
                "Paystack transfer failed: {}",
                err
            )));
        }
    };

    // 9. update withdrawal paystack_transfer_code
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

    // 10. return withdrawal DTO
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
