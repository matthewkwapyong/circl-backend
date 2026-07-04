CREATE SCHEMA IF NOT EXISTS gateway;

CREATE TABLE gateway.audit_logs (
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

CREATE INDEX idx_audit_logs_user_id
    ON gateway.audit_logs(user_id);
CREATE INDEX idx_audit_logs_created_at
    ON gateway.audit_logs(created_at DESC);
CREATE INDEX idx_audit_logs_request_id
    ON gateway.audit_logs(request_id);