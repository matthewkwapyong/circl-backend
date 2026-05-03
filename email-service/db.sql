CREATE SCHEMA IF NOT EXISTS notification;

CREATE TABLE notification.processed_events (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL UNIQUE,    -- RabbitMQ message id
    event_type TEXT NOT NULL,
    processed_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX idx_processed_events_event_id 
    ON notification.processed_events(event_id);

CREATE TABLE notification.notification_log (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL,
    recipient_email TEXT NOT NULL,
    event_type TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'sent'
        CHECK (status IN ('sent', 'failed')),
    error TEXT,
    sent_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX idx_notification_log_event_id 
    ON notification.notification_log(event_id);
CREATE INDEX idx_notification_log_recipient 
    ON notification.notification_log(recipient_email);