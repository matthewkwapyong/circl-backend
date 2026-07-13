    -- Users
CREATE TABLE IF NOT EXISTS users (
  id  TEXT NOT NULL PRIMARY KEY,                   -- CUID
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
  (3, 'user');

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
  updated_at TIMESTAMP NOT NULL DEFAULT now()
);
ALTER TABLE refresh_tokens 
	ADD COLUMN previous_token_id TEXT REFERENCES refresh_tokens(id) ON DELETE CASCADE;

ALTER TABLE refresh_tokens
ADD COLUMN device_fingerprint TEXT,
ADD COLUMN user_agent TEXT,
ADD COLUMN ip_address TEXT,
ADD COLUMN last_used_at TIMESTAMP;

CREATE INDEX idx_refresh_tokens_user_id ON refresh_tokens(user_id);

CREATE INDEX idx_refresh_tokens_expires_at 
ON refresh_tokens(expires_at);

-- Login attempts
CREATE TABLE IF NOT EXISTS login_attempts (
  id TEXT PRIMARY KEY,               -- CUID
  email TEXT,
  ip_address INET,
  success BOOLEAN NOT NULL,
  created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX idx_login_attempts_email ON login_attempts(email);
CREATE INDEX idx_login_attempts_ip ON login_attempts(ip_address);

-- Communities
CREATE TABLE IF NOT EXISTS communities (
  id TEXT PRIMARY KEY,               -- CUID
  owner_id TEXT NOT NULL REFERENCES users(id),
  name TEXT NOT NULL,
  description TEXT,
  is_private BOOLEAN NOT NULL DEFAULT TRUE,
  created_at TIMESTAMP NOT NULL DEFAULT now()
);

-- Community members
CREATE TABLE IF NOT EXISTS community_members (
  community_id TEXT NOT NULL REFERENCES communities(id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  role TEXT NOT NULL
    CHECK (role IN ('owner','admin','member')),
  joined_at TIMESTAMP NOT NULL DEFAULT now(),
  PRIMARY KEY (community_id, user_id)
);

CREATE INDEX idx_community_members_user_id ON community_members(user_id);

-- Community settings
CREATE TABLE IF NOT EXISTS community_settings (
  community_id TEXT PRIMARY KEY REFERENCES communities(id) ON DELETE CASCADE,
  -- allow_chat BOOLEAN NOT NULL DEFAULT TRUE,
  allow_invites BOOLEAN NOT NULL DEFAULT TRUE
);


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

CREATE INDEX idx_user_tokens_user_id ON user_tokens(user_id);
CREATE INDEX idx_user_tokens_token_type ON user_tokens(token_type);


CREATE TABLE user_identities (
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,

    provider TEXT NOT NULL,                   -- 'google', 'github', 'apple'
    provider_user_id TEXT NOT NULL,           -- OAuth "sub" / user id

    email TEXT,                               -- provider email (optional)
    created_at TIMESTAMP NOT NULL DEFAULT now(),

    UNIQUE (provider, provider_user_id)
);

CREATE INDEX idx_user_identities_user_id
    ON user_identities(user_id);
