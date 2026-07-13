CREATE SCHEMA IF NOT EXISTS inapp;

CREATE TABLE inapp.notifications (
    id TEXT PRIMARY KEY,
    recipient_id TEXT NOT NULL,        -- ref: auth.users(id)
    actor_id TEXT,                     -- who triggered it (ref: auth.users(id))
    type TEXT NOT NULL,
    -- types: post_liked, post_commented, comment_replied,
    --        comment_liked, member_joined, new_post_in_community
    entity_type TEXT NOT NULL,         -- post | comment | community
    entity_id TEXT NOT NULL,           -- id of the liked/commented thing
    community_id TEXT,                 -- context
    message TEXT NOT NULL,             -- "john liked your post"
    is_read BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE TABLE inapp.processed_events (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL UNIQUE,    -- RabbitMQ message id
    processed_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX idx_processed_events_event_id 
    ON inapp.processed_events(event_id);

CREATE INDEX idx_notifications_recipient_id 
    ON inapp.notifications(recipient_id);
CREATE INDEX idx_notifications_is_read 
    ON inapp.notifications(recipient_id, is_read);
CREATE INDEX idx_notifications_created_at 
    ON inapp.notifications(created_at DESC);

-- v2
CREATE TABLE inapp.notifications_v2 (
    id TEXT PRIMARY KEY,
    recipient_id TEXT NOT NULL,
    type TEXT NOT NULL,
    is_read BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    meta_data JSONB
);

CREATE INDEX idx_notifications_v2_recipient_id 
    ON inapp.notifications_v2(recipient_id);
CREATE INDEX idx_notifications_v2_is_read 
    ON inapp.notifications_v2(recipient_id, is_read);
CREATE INDEX idx_notifications_v2_created_at 
    ON inapp.notifications_v2(created_at DESC);

ALTER TABLE inapp.notifications_v2 ADD COLUMN actor_id TEXT NOT NULL;