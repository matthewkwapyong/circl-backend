CREATE SCHEMA IF NOT EXISTS wallet;

CREATE TABLE wallet.wallets (
    id TEXT PRIMARY KEY,
    owner_id TEXT NOT NULL UNIQUE,    -- ref: auth.users(id)
    currency TEXT NOT NULL DEFAULT 'NGN',
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

-- balances are never stored directly
-- always derived from ledger entries
CREATE TABLE wallet.ledger_entries (
    id TEXT PRIMARY KEY,
    wallet_id TEXT NOT NULL REFERENCES wallet.wallets(id),
    type TEXT NOT NULL
        CHECK (type IN ('credit', 'debit')),
    amount NUMERIC(20, 8) NOT NULL,
    currency TEXT NOT NULL DEFAULT 'NGN',
    description TEXT NOT NULL,
    reference TEXT NOT NULL UNIQUE,    -- idempotency key
    metadata JSONB,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX idx_ledger_wallet_id 
    ON wallet.ledger_entries(wallet_id);
CREATE INDEX idx_ledger_created_at 
    ON wallet.ledger_entries(created_at DESC);
CREATE INDEX idx_ledger_reference 
    ON wallet.ledger_entries(reference);

CREATE TABLE wallet.withdrawals (
    id TEXT PRIMARY KEY,
    wallet_id TEXT NOT NULL REFERENCES wallet.wallets(id),
    amount NUMERIC(20, 8) NOT NULL,
    currency TEXT NOT NULL DEFAULT 'NGN',
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'processing', 'completed', 'failed')),
    bank_code TEXT NOT NULL,
    account_number TEXT NOT NULL,
    account_name TEXT NOT NULL,
    paystack_transfer_code TEXT,
    paystack_recipient_code TEXT,
    failure_reason TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX idx_withdrawals_wallet_id 
    ON wallet.withdrawals(wallet_id);