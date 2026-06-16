CREATE SCHEMA IF NOT EXISTS subscription;

CREATE TABLE subscription.subscription_plans (
    id TEXT PRIMARY KEY,
    community_id TEXT NOT NULL,
    name TEXT NOT NULL,
    -- description TEXT,
    paystack_plan_code TEXT NOT NULL,
    interval TEXT NOT NULL,
    amount NUMERIC(20, 8) NOT NULL,
    currency TEXT NOT NULL DEFAULT 'NGN',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    -- gateway plan ids
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now(),
    UNIQUE (community_id)  -- one plan per community
);

CREATE TABLE subscription.subscriptions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,              -- ref: auth.users(id)
    community_id TEXT NOT NULL,
    plan_id TEXT NOT NULL REFERENCES subscription.subscription_plans(id),
    interval TEXT NOT NULL
        CHECK (interval IN ('month', 'year')),
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'active', 'cancelled', 'expired', 'past_due')),

    -- gateway specific ids
    paystack_subscription_code TEXT,
    paystack_customer_code TEXT,
    paystack_email_token TEXT,           -- used to manage subscription on paystack
    current_period_start TIMESTAMP,
    current_period_end TIMESTAMP,
    cancelled_at TIMESTAMP,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now(),
    UNIQUE (user_id, community_id)     -- one subscription per user per community
);
CREATE INDEX idx_subscriptions_user_id
    ON subscription.subscriptions(user_id);
CREATE INDEX idx_subscriptions_community_id
    ON subscription.subscriptions(community_id);
CREATE INDEX idx_subscriptions_status
    ON subscription.subscriptions(status);
CREATE INDEX idx_subscriptions_paystack_code
    ON subscription.subscriptions(paystack_subscription_code);

    CREATE TABLE subscription.customers (
        user_id TEXT PRIMARY KEY,       -- ref: auth.users(id)
        paystack_customer_code TEXT NOT NULL,
        paystack_customer_id TEXT,
        created_at TIMESTAMP NOT NULL DEFAULT now()
);

    CREATE TABLE subscription.member_access (
        user_id TEXT NOT NULL,
        community_id TEXT NOT NULL,
        has_access BOOLEAN NOT NULL DEFAULT FALSE,
        expires_at TIMESTAMP,
        updated_at TIMESTAMP NOT NULL DEFAULT now(),
        PRIMARY KEY (user_id, community_id)
    );

    CREATE INDEX idx_member_access_user_id
        ON subscription.member_access(user_id);

        CREATE TABLE subscription.invoices (
            id TEXT PRIMARY KEY,
            subscription_id TEXT NOT NULL REFERENCES subscription.subscriptions(id),
            amount NUMERIC(20, 8) NOT NULL,
            currency TEXT NOT NULL DEFAULT 'NGN',
            status TEXT NOT NULL DEFAULT 'pending'
                CHECK (status IN ('pending', 'paid', 'failed')),
            paystack_reference TEXT UNIQUE,
            access_code TEXT NOT NULL
            paid_at TIMESTAMP,
            created_at TIMESTAMP NOT NULL DEFAULT now()
        );

        CREATE INDEX idx_invoices_subscription_id
            ON subscription.invoices(subscription_id);

        CREATE TABLE subscription.processed_webhook_events (
            paystack_reference TEXT PRIMARY KEY,
            created_at TIMESTAMP NOT NULL DEFAULT now()
        );
