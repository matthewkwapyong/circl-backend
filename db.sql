-- =============================================================================
-- CONSOLIDATED DATABASE SCHEMA FOR ALL MICROSERVICES
-- Schemas: public (auth), gateway, community, notification, inapp, subscription, wallet
-- =============================================================================

-- =============================================================================
-- 1. PUBLIC SCHEMA (AUTH & USERS)
-- =============================================================================

CREATE TABLE IF NOT EXISTS users (
    id TEXT NOT NULL PRIMARY KEY,                   -- CUID
    firstname TEXT,
    lastname TEXT,
    email TEXT NOT NULL UNIQUE,
    username TEXT UNIQUE,
    email_verified BOOLEAN NOT NULL DEFAULT FALSE,
    has_profile_picture BOOLEAN NOT NULL DEFAULT FALSE,
    password_hash TEXT,
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active','suspended')),
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

-- Roles
CREATE TABLE IF NOT EXISTS roles (
    id SMALLINT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

INSERT INTO roles (id, name) VALUES
    (1, 'admin'),
    (2, 'creator'),
    (3, 'user')
ON CONFLICT (id) DO NOTHING;

-- User global roles (many-to-many)
CREATE TABLE IF NOT EXISTS user_roles (
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id SMALLINT NOT NULL REFERENCES roles(id),
    PRIMARY KEY (user_id, role_id)
);

-- Refresh tokens
CREATE TABLE IF NOT EXISTS refresh_tokens (
    id TEXT PRIMARY KEY,               -- CUID
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL,
    revoked BOOLEAN NOT NULL DEFAULT FALSE,
    expires_at TIMESTAMP NOT NULL,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now(),
    previous_token_id TEXT REFERENCES refresh_tokens(id) ON DELETE CASCADE,
    device_fingerprint TEXT,
    user_agent TEXT,
    ip_address TEXT,
    last_used_at TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_refresh_tokens_user_id ON refresh_tokens(user_id);
CREATE INDEX IF NOT EXISTS idx_refresh_tokens_expires_at ON refresh_tokens(expires_at);

-- Login attempts
CREATE TABLE IF NOT EXISTS login_attempts (
    id TEXT PRIMARY KEY,               -- CUID
    email TEXT,
    ip_address INET,
    success BOOLEAN NOT NULL,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_login_attempts_email ON login_attempts(email);
CREATE INDEX IF NOT EXISTS idx_login_attempts_ip ON login_attempts(ip_address);

-- User Tokens
CREATE TABLE IF NOT EXISTS user_tokens (
    id TEXT PRIMARY KEY,                 -- CUID
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token TEXT NOT NULL UNIQUE,
    token_type TEXT NOT NULL             -- 'email_verification', 'refresh', 'password_reset'
        CHECK (token_type IN ('email_verification', 'refresh', 'password_reset')),
    expires_at TIMESTAMP NOT NULL,
    used BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_user_tokens_user_id ON user_tokens(user_id);
CREATE INDEX IF NOT EXISTS idx_user_tokens_token_type ON user_tokens(token_type);

-- User Identities (OAuth)
CREATE TABLE IF NOT EXISTS user_identities (
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,                   -- 'google', 'github', 'apple'
    provider_user_id TEXT NOT NULL,           -- OAuth "sub" / user id
    email TEXT,                               -- provider email (optional)
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    UNIQUE (provider, provider_user_id)
);

CREATE INDEX IF NOT EXISTS idx_user_identities_user_id ON user_identities(user_id);


-- =============================================================================
-- 2. GATEWAY SCHEMA
-- =============================================================================

CREATE SCHEMA IF NOT EXISTS gateway;

CREATE TABLE IF NOT EXISTS gateway.audit_logs (
    id TEXT PRIMARY KEY,
    request_id TEXT NOT NULL,
    user_id TEXT,
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    status_code INTEGER,
    ip_address TEXT,
    user_agent TEXT,
    duration_ms INTEGER,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_user_id ON gateway.audit_logs(user_id);
CREATE INDEX IF NOT EXISTS idx_audit_logs_created_at ON gateway.audit_logs(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_logs_request_id ON gateway.audit_logs(request_id);


-- =============================================================================
-- 3. COMMUNITY SCHEMA
-- =============================================================================

CREATE SCHEMA IF NOT EXISTS community;

CREATE TABLE IF NOT EXISTS community.communities (
    id TEXT PRIMARY KEY,
    owner_id TEXT NOT NULL,              -- ref: auth users(id)
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    description TEXT,
    avatar_url TEXT,
    banner_url TEXT,
    is_private BOOLEAN NOT NULL DEFAULT FALSE,
    is_paid BOOLEAN NOT NULL DEFAULT FALSE,
    member_count INTEGER NOT NULL DEFAULT 0,
    is_deleted BOOLEAN NOT NULL DEFAULT FALSE,
    deleted_at TIMESTAMP,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS community.community_settings (
    community_id TEXT PRIMARY KEY REFERENCES community.communities(id) ON DELETE CASCADE,
    allow_posts BOOLEAN NOT NULL DEFAULT TRUE,
    allow_comments BOOLEAN NOT NULL DEFAULT TRUE,
    require_approval BOOLEAN NOT NULL DEFAULT FALSE,
    post_approval BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE IF NOT EXISTS community.tags (
    name TEXT PRIMARY KEY
);

INSERT INTO community.tags (name) VALUES
    ('Financing'),
    ('Lifestyle'),
    ('Community'),
    ('Wellness'),
    ('Travel'),
    ('Creativity'),
    ('Growth'),
    ('Technology'),
    ('Education'),
    ('Gaming'),
    ('Sports'),
    ('Entertainment'),
    ('Food'),
    ('Business')
ON CONFLICT (name) DO NOTHING;

CREATE TABLE IF NOT EXISTS community.community_tags (
    community_id TEXT NOT NULL REFERENCES community.communities(id) ON DELETE CASCADE,
    tag_name TEXT NOT NULL REFERENCES community.tags(name) ON UPDATE CASCADE ON DELETE CASCADE,
    PRIMARY KEY (community_id, tag_name)
);

CREATE INDEX IF NOT EXISTS idx_community_tags_tag_name ON community.community_tags(tag_name);

CREATE TABLE IF NOT EXISTS community.members (
    community_id TEXT NOT NULL REFERENCES community.communities(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL,               -- ref: auth users(id)
    role TEXT NOT NULL DEFAULT 'member'
        CHECK (role IN ('owner', 'moderator', 'member')),
    state TEXT NOT NULL DEFAULT 'accepted'
        CHECK (state IN ('accepted', 'pending')),
    joined_at TIMESTAMP NOT NULL DEFAULT now(),
    PRIMARY KEY (community_id, user_id)
);

CREATE TABLE IF NOT EXISTS community.posts (
    id TEXT PRIMARY KEY,
    community_id TEXT NOT NULL REFERENCES community.communities(id) ON DELETE CASCADE,
    author_id TEXT NOT NULL,             -- ref: auth users(id)
    post_type TEXT NOT NULL DEFAULT 'text'
        CHECK (post_type IN ('text', 'link', 'image')),
    title TEXT,
    body TEXT,
    link_url TEXT,
    likes INTEGER NOT NULL DEFAULT 0,
    comment_count INTEGER NOT NULL DEFAULT 0,
    is_pinned BOOLEAN NOT NULL DEFAULT FALSE,
    is_locked BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_posts_community_id ON community.posts(community_id);
CREATE INDEX IF NOT EXISTS idx_posts_author_id ON community.posts(author_id);
CREATE INDEX IF NOT EXISTS idx_posts_created_at ON community.posts(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_posts_is_pinned ON community.posts(is_pinned);

CREATE TABLE IF NOT EXISTS community.post_media (
    id TEXT PRIMARY KEY,
    post_id TEXT NOT NULL REFERENCES community.posts(id) ON DELETE CASCADE,
    url TEXT NOT NULL,
    media_type TEXT NOT NULL DEFAULT 'image'
        CHECK (media_type IN ('image', 'video')),
    position INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_post_media_post_id ON community.post_media(post_id);

CREATE TABLE IF NOT EXISTS community.comments (
    id TEXT PRIMARY KEY,
    post_id TEXT NOT NULL REFERENCES community.posts(id) ON DELETE CASCADE,
    author_id TEXT NOT NULL,             -- ref: auth users(id)
    parent_id TEXT REFERENCES community.comments(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    likes INTEGER NOT NULL DEFAULT 0,
    is_deleted BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_comments_post_id ON community.comments(post_id);
CREATE INDEX IF NOT EXISTS idx_comments_parent_id ON community.comments(parent_id);
CREATE INDEX IF NOT EXISTS idx_comments_author_id ON community.comments(author_id);

CREATE TABLE IF NOT EXISTS community.votes (
    user_id TEXT NOT NULL,               -- ref: auth users(id)
    target_id TEXT NOT NULL,
    target_type TEXT NOT NULL
        CHECK (target_type IN ('post', 'comment')),
    value SMALLINT NOT NULL
        CHECK (value IN (1, -1)),
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, target_id, target_type)
);

CREATE INDEX IF NOT EXISTS idx_votes_target_id ON community.votes(target_id);
CREATE INDEX IF NOT EXISTS idx_votes_user_id ON community.votes(user_id);
CREATE INDEX IF NOT EXISTS idx_votes_target_type ON community.votes(target_type);

CREATE TABLE IF NOT EXISTS community.channels (
    id TEXT PRIMARY KEY,
    community_id TEXT NOT NULL REFERENCES community.communities(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT,
    type TEXT NOT NULL DEFAULT 'text'
        CHECK (type IN ('text', 'announcement')),
    position INTEGER NOT NULL DEFAULT 0,
    is_private BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    UNIQUE (community_id, name)
);

CREATE TABLE IF NOT EXISTS community.messages (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL REFERENCES community.channels(id) ON DELETE CASCADE,
    author_id TEXT NOT NULL,
    body TEXT NOT NULL,
    is_deleted BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_messages_channel_id ON community.messages(channel_id);
CREATE INDEX IF NOT EXISTS idx_messages_created_at ON community.messages(created_at DESC);

CREATE TABLE IF NOT EXISTS community.users (
    id TEXT PRIMARY KEY,        -- same id as auth users
    username TEXT NOT NULL,
    avatar_url TEXT,
    synced_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS community.member_access (
    user_id TEXT NOT NULL,
    community_id TEXT NOT NULL REFERENCES community.communities(id) ON DELETE CASCADE,
    has_access BOOLEAN NOT NULL DEFAULT FALSE,
    expires_at TIMESTAMP,
    PRIMARY KEY (user_id, community_id)
);

CREATE TABLE IF NOT EXISTS community.trending_communities (
    community_id TEXT PRIMARY KEY REFERENCES community.communities(id) ON DELETE CASCADE,
    score INTEGER NOT NULL DEFAULT 0,
    posts_7d INTEGER NOT NULL DEFAULT 0,
    comments_7d INTEGER NOT NULL DEFAULT 0,
    rank INTEGER NOT NULL,
    calculated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_trending_rank ON community.trending_communities(rank);


-- =============================================================================
-- 4. EMAIL / NOTIFICATION SCHEMA
-- =============================================================================

CREATE SCHEMA IF NOT EXISTS notification;

CREATE TABLE IF NOT EXISTS notification.processed_events (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL UNIQUE,    -- RabbitMQ message id
    event_type TEXT NOT NULL,
    processed_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_processed_events_event_id ON notification.processed_events(event_id);

CREATE TABLE IF NOT EXISTS notification.notification_log (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL,
    recipient_email TEXT NOT NULL,
    event_type TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'sent'
        CHECK (status IN ('sent', 'failed')),
    error TEXT,
    sent_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_notification_log_event_id ON notification.notification_log(event_id);
CREATE INDEX IF NOT EXISTS idx_notification_log_recipient ON notification.notification_log(recipient_email);


-- =============================================================================
-- 5. IN-APP NOTIFICATION SCHEMA
-- =============================================================================

CREATE SCHEMA IF NOT EXISTS inapp;

CREATE TABLE IF NOT EXISTS inapp.notifications (
    id TEXT PRIMARY KEY,
    recipient_id TEXT NOT NULL,        -- ref: auth users(id)
    actor_id TEXT,                     -- ref: auth users(id)
    type TEXT NOT NULL,
    entity_type TEXT NOT NULL,         -- post | comment | community
    entity_id TEXT NOT NULL,           -- id of target entity
    community_id TEXT,
    message TEXT NOT NULL,
    is_read BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS inapp.processed_events (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL UNIQUE,    -- RabbitMQ message id
    processed_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_inapp_processed_events_event_id ON inapp.processed_events(event_id);
CREATE INDEX IF NOT EXISTS idx_notifications_recipient_id ON inapp.notifications(recipient_id);
CREATE INDEX IF NOT EXISTS idx_notifications_is_read ON inapp.notifications(recipient_id, is_read);
CREATE INDEX IF NOT EXISTS idx_notifications_created_at ON inapp.notifications(created_at DESC);

CREATE TABLE IF NOT EXISTS inapp.notifications_v2 (
    id TEXT PRIMARY KEY,
    recipient_id TEXT NOT NULL,
    actor_id TEXT NOT NULL,
    type TEXT NOT NULL,
    is_read BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    meta_data JSONB
);

CREATE INDEX IF NOT EXISTS idx_notifications_v2_recipient_id ON inapp.notifications_v2(recipient_id);
CREATE INDEX IF NOT EXISTS idx_notifications_v2_is_read ON inapp.notifications_v2(recipient_id, is_read);
CREATE INDEX IF NOT EXISTS idx_notifications_v2_created_at ON inapp.notifications_v2(created_at DESC);


-- =============================================================================
-- 6. SUBSCRIPTION SCHEMA
-- =============================================================================

CREATE SCHEMA IF NOT EXISTS subscription;

CREATE TABLE IF NOT EXISTS subscription.subscription_plans (
    id TEXT PRIMARY KEY,
    community_id TEXT NOT NULL,
    name TEXT NOT NULL,
    paystack_plan_code TEXT NOT NULL,
    interval TEXT NOT NULL,
    amount NUMERIC(20, 8) NOT NULL,
    currency TEXT NOT NULL DEFAULT 'NGN',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now(),
    UNIQUE (community_id)
);

CREATE TABLE IF NOT EXISTS subscription.subscriptions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,              -- ref: auth users(id)
    community_id TEXT NOT NULL,
    plan_id TEXT NOT NULL REFERENCES subscription.subscription_plans(id),
    interval TEXT NOT NULL
        CHECK (interval IN ('month', 'year')),
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'active', 'cancelled', 'expired', 'past_due')),
    paystack_subscription_code TEXT,
    paystack_customer_code TEXT,
    paystack_email_token TEXT,
    current_period_start TIMESTAMP,
    current_period_end TIMESTAMP,
    cancelled_at TIMESTAMP,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now(),
    UNIQUE (user_id, community_id)
);

CREATE INDEX IF NOT EXISTS idx_subscriptions_user_id ON subscription.subscriptions(user_id);
CREATE INDEX IF NOT EXISTS idx_subscriptions_community_id ON subscription.subscriptions(community_id);
CREATE INDEX IF NOT EXISTS idx_subscriptions_status ON subscription.subscriptions(status);
CREATE INDEX IF NOT EXISTS idx_subscriptions_paystack_code ON subscription.subscriptions(paystack_subscription_code);

CREATE TABLE IF NOT EXISTS subscription.customers (
    user_id TEXT PRIMARY KEY,       -- ref: auth users(id)
    paystack_customer_code TEXT NOT NULL,
    paystack_customer_id TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS subscription.member_access (
    user_id TEXT NOT NULL,
    community_id TEXT NOT NULL,
    has_access BOOLEAN NOT NULL DEFAULT FALSE,
    expires_at TIMESTAMP,
    updated_at TIMESTAMP NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, community_id)
);

CREATE INDEX IF NOT EXISTS idx_member_access_user_id ON subscription.member_access(user_id);

CREATE TABLE IF NOT EXISTS subscription.invoices (
    id TEXT PRIMARY KEY,
    subscription_id TEXT NOT NULL REFERENCES subscription.subscriptions(id),
    amount NUMERIC(20, 8) NOT NULL,
    currency TEXT NOT NULL DEFAULT 'NGN',
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'paid', 'failed')),
    paystack_reference TEXT UNIQUE,
    access_code TEXT NOT NULL,
    paid_at TIMESTAMP,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_invoices_subscription_id ON subscription.invoices(subscription_id);

CREATE TABLE IF NOT EXISTS subscription.processed_webhook_events (
    paystack_reference TEXT PRIMARY KEY,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);


-- =============================================================================
-- 7. WALLET SCHEMA
-- =============================================================================

CREATE SCHEMA IF NOT EXISTS wallet;

CREATE TABLE IF NOT EXISTS wallet.wallets (
    id TEXT PRIMARY KEY,
    owner_id TEXT NOT NULL UNIQUE,    -- ref: auth users(id)
    currency TEXT NOT NULL DEFAULT 'NGN',
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS wallet.ledger_entries (
    id TEXT PRIMARY KEY,
    wallet_id TEXT NOT NULL REFERENCES wallet.wallets(id),
    type TEXT NOT NULL
        CHECK (type IN ('credit', 'debit')),
    amount NUMERIC(20, 8) NOT NULL,
    currency TEXT NOT NULL DEFAULT 'NGN',
    description TEXT NOT NULL,
    reference TEXT NOT NULL UNIQUE,
    metadata JSONB,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_ledger_wallet_id ON wallet.ledger_entries(wallet_id);
CREATE INDEX IF NOT EXISTS idx_ledger_created_at ON wallet.ledger_entries(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_ledger_reference ON wallet.ledger_entries(reference);

CREATE TABLE IF NOT EXISTS wallet.withdrawals (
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

CREATE INDEX IF NOT EXISTS idx_withdrawals_wallet_id ON wallet.withdrawals(wallet_id);
