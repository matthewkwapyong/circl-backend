CREATE SCHEMA IF NOT EXISTS community;

CREATE TABLE community.communities (
    id TEXT PRIMARY KEY,
    owner_id TEXT NOT NULL,              -- ref: auth.users(id)
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    description TEXT,
    avatar_url TEXT,
    banner_url TEXT,
    is_private BOOLEAN NOT NULL DEFAULT FALSE,
    is_paid BOOLEAN NOT NULL DEFAULT FALSE,
    member_count INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);
ALTER TABLE community.communities
ADD COLUMN is_deleted BOOLEAN NOT NULL DEFAULT FALSE,
ADD COLUMN deleted_at TIMESTAMP;


CREATE TABLE community.community_settings (
    community_id TEXT PRIMARY KEY REFERENCES community.communities(id) ON DELETE CASCADE,
    allow_posts BOOLEAN NOT NULL DEFAULT TRUE,
    allow_comments BOOLEAN NOT NULL DEFAULT TRUE,
    -- allow_chat BOOLEAN NOT NULL DEFAULT TRUE,
    require_approval BOOLEAN NOT NULL DEFAULT FALSE,
    post_approval BOOLEAN NOT NULL DEFAULT FALSE
);
CREATE TABLE community.tags (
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

CREATE TABLE community.community_tags (
    community_id TEXT NOT NULL REFERENCES community.communities(id) ON DELETE CASCADE,
    tag_name TEXT NOT NULL REFERENCES community.tags(name) ON UPDATE CASCADE ON DELETE CASCADE,
    PRIMARY KEY (community_id, tag_name)
);
CREATE INDEX idx_community_tags_tag_name ON community.community_tags(tag_name);


CREATE TABLE community.members (
    community_id TEXT NOT NULL REFERENCES community.communities(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL,               -- ref: auth.users(id)
		    role TEXT NOT NULL DEFAULT 'member'
        CHECK (role IN ('owner', 'moderator', 'member')),
    state TEXT NOT NULL DEFAULT 'accepted'
        CHECK (state IN ('accepted', 'pending')),
    joined_at TIMESTAMP NOT NULL DEFAULT now(),
    PRIMARY KEY (community_id, user_id)
);


CREATE TABLE community.posts (
    id TEXT PRIMARY KEY,
    community_id TEXT NOT NULL REFERENCES community.communities(id) ON DELETE CASCADE,
    author_id TEXT NOT NULL,             -- ref: auth.users(id)
    post_type TEXT NOT NULL DEFAULT 'text'
        CHECK (post_type IN ('text', 'link', 'image')),
    title TEXT,                          -- optional for image posts
    body TEXT,                           -- optional for all types
    link_url TEXT,                       -- only for link posts
    likes INTEGER NOT NULL DEFAULT 0,
    comment_count INTEGER NOT NULL DEFAULT 0,
    is_pinned BOOLEAN NOT NULL DEFAULT FALSE,
    is_locked BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);



CREATE INDEX idx_posts_community_id ON community.posts(community_id);
CREATE INDEX idx_posts_author_id ON community.posts(author_id);
CREATE INDEX idx_posts_created_at ON community.posts(created_at DESC);
CREATE INDEX idx_posts_is_pinned ON community.posts(is_pinned);

CREATE TABLE community.post_media (
    id TEXT PRIMARY KEY,
    post_id TEXT NOT NULL REFERENCES community.posts(id) ON DELETE CASCADE,
    url TEXT NOT NULL,
    media_type TEXT NOT NULL DEFAULT 'image'
        CHECK (media_type IN ('image', 'video')),
    position INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX idx_post_media_post_id ON community.post_media(post_id);

CREATE TABLE community.comments (
    id TEXT PRIMARY KEY,
    post_id TEXT NOT NULL REFERENCES community.posts(id) ON DELETE CASCADE,
    author_id TEXT NOT NULL,             -- ref: auth.users(id)
    parent_id TEXT REFERENCES community.comments(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    likes INTEGER NOT NULL DEFAULT 0,
    is_deleted BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX idx_comments_post_id ON community.comments(post_id);
CREATE INDEX idx_comments_parent_id ON community.comments(parent_id);
CREATE INDEX idx_comments_author_id ON community.comments(author_id);

CREATE TABLE community.votes (
    user_id TEXT NOT NULL,               -- ref: auth.users(id)
    target_id TEXT NOT NULL,
    target_type TEXT NOT NULL
        CHECK (target_type IN ('post', 'comment')),
    value SMALLINT NOT NULL
        CHECK (value IN (1, -1)),
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, target_id, target_type)
);

CREATE INDEX idx_votes_target_id ON community.votes(target_id);
CREATE INDEX idx_votes_user_id ON community.votes(user_id);
CREATE INDEX idx_votes_target_type ON community.votes(target_type);



CREATE TABLE community.channels (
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

-- chat messages belong to channels
CREATE TABLE community.messages (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL REFERENCES community.channels(id) ON DELETE CASCADE,
    author_id TEXT NOT NULL,
    body TEXT NOT NULL,
    is_deleted BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX idx_messages_channel_id ON community.messages(channel_id);
CREATE INDEX idx_messages_created_at ON community.messages(created_at DESC);


CREATE TABLE community.users (
    id TEXT PRIMARY KEY,        -- same id as auth.users
    username TEXT NOT NULL,
    avatar_url TEXT,
    synced_at TIMESTAMP NOT NULL DEFAULT now()
);

-- simple table, subscription-service writes to it via events
CREATE TABLE community.member_access (
    user_id TEXT NOT NULL,
    community_id TEXT NOT NULL,
    has_access BOOLEAN NOT NULL DEFAULT FALSE,
    expires_at TIMESTAMP,
    PRIMARY KEY (user_id, community_id)
);
ALTER TABLE community.member_access
ADD CONSTRAINT fk_member_access_community 
FOREIGN KEY (community_id) REFERENCES community.communities(id) ON DELETE CASCADE;


CREATE TABLE IF NOT EXISTS community.trending_communities (
    community_id TEXT PRIMARY KEY REFERENCES community.communities(id) ON DELETE CASCADE,
    score INTEGER NOT NULL DEFAULT 0,
    posts_7d INTEGER NOT NULL DEFAULT 0,
    comments_7d INTEGER NOT NULL DEFAULT 0,
    rank INTEGER NOT NULL,
    calculated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_trending_rank ON community.trending_communities(rank);



