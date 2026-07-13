use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "type")]
pub enum InAppEvent {
    #[serde(rename = "notification.member_role_change")]
    MemberRoleChange {
        event_id: String,
        role: String,
        community_id: String,
        recipient_id: String,      
    },
    #[serde(rename = "notification.member_leave_community")]
    MemberLeavesCommunity {
        event_id: String,
        user_id: String,
        community_id: String,
        recipient_id: String,       // community owner
    },
    
    #[serde(rename = "notification.member_removed_from_community")]
    MemberRemovedFromCommunity {
        event_id: String,
        user_id: String,
        community_id: String,
        recipient_id: String,       
    },
    
    #[serde(rename = "notification.member_joined")]
    MemberJoined {
        event_id: String,
        actor_id: String,
        actor_username: String,
        community_id: String,
        community_name: String,
        recipient_id: String,       // community owner
    },   
    
    #[serde(rename = "notification.post_liked")]
    PostLiked {
        event_id: String,
        actor_id: String,
        actor_username: String,
        post_id: String,
        post_title: String,
        community_slug: String,
        recipient_id: String,       // post author
    },
    
    #[serde(rename = "notification.post_commented")]
    PostCommented {
        event_id: String,
        actor_id: String,
        actor_username: String,
        post_id: String,
        post_title: String,
        comment_id: String,
        comment_preview: String,    // first 100 chars of comment
        community_slug: String,
        recipient_id: String,       // post author
    },
    
    #[serde(rename = "notification.comment_replied")]
    CommentReplied {
        event_id: String,
        actor_id: String,
        actor_username: String,
        comment_id: String,         // the new reply
        comment_preview: String,    // first 100 chars of reply
        parent_comment_id: String,  // comment being replied to
        post_id: String,
        community_slug: String,
        recipient_id: String,       // parent comment author
    },
    
    #[serde(rename = "notification.comment_liked")]
    CommentLiked {
        event_id: String,
        actor_id: String,
        actor_username: String,
        comment_id: String,
        comment_preview: String,    // first 100 chars of comment
        post_id: String,
        community_slug: String,
        recipient_id: String,       // comment author
    },
    
}