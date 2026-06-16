// shared/src/events.rs
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "type")]
pub enum AppEvent {
    #[serde(rename = "email.verification_requested")]
    EmailVerificationRequested {
        event_id: String,
        user_id: String,
        email: String,
        username: Option<String>,
        token: String,
    },

    #[serde(rename = "email.password_reset_requested")]
    PasswordResetRequested {
        event_id: String,
        user_id: String,
        email: String,
        token: String,
    },

    #[serde(rename = "subscription.activated")]
    SubscriptionActivated {
        event_id: String,
        user_id: String,
        email: String,
        community_name: String,
        community_id: String,
        owner_id: String,        
        subscription_id: String, 
        amount: String,          
        interval: String,
        current_period_end: String,
    },

    #[serde(rename = "subscription.cancelled")]
    SubscriptionCancelled {
        event_id: String,
        user_id: String,
        email: String,
        community_name: String,
        community_id: String,
        access_until: String,
    },

    #[serde(rename = "subscription.payment_failed")]
    SubscriptionPaymentFailed {
        event_id: String,
        user_id: String,
        email: String,
        community_name: String,
        community_id: String,
    },

    #[serde(rename = "subscription.expired")]
    SubscriptionExpired {
        event_id: String,
        user_id: String,
        // email: String,
        // community_name: String,
        community_id: String,
    },
    #[serde(rename = "payment.subscription_charge_success")]
    SubscriptionChargeSuccess {
        event_id: String,
        subscription_id: String,
        community_id: String,
        owner_id: String,
        user_id: String,
        amount: String,          
        currency: String,
        paystack_reference: String,
    },
    
    #[serde(rename = "payment.transfer_success")]
    TransferSuccess {
        event_id: String,
        withdrawal_id: String,
        wallet_id: String,
        paystack_transfer_code: String,
    },
    
    #[serde(rename = "payment.transfer_failed")]
    TransferFailed {
        event_id: String,
        withdrawal_id: String,
        wallet_id: String,
        paystack_transfer_code: String,
        failure_reason: String,
    },
    
    #[serde(rename = "community.created")]
    CommunityCreated {
        event_id: String,
        community_id: String,
        owner_id: String,
        is_paid: bool,
    },

    #[serde(rename = "community.deleted")]
    CommunityDeletionRequested {
        event_id: String,
        community_id: String,
        owner_id: String,
        deleted_at: String,
    },
    #[serde(rename = "community.user_info_change")]
    CommunityUserInfoChange { event_id: String },

    #[serde(rename = "notification.post_liked")]
    PostLiked {
        event_id: String,
        actor_id: String,
        actor_username: String,
        post_id: String,
        post_title: String,
        community_id: String,
        recipient_id: String,
    },

    #[serde(rename = "notification.post_commented")]
    PostCommented {
        event_id: String,
        actor_id: String,
        actor_username: String,
        post_id: String,
        post_title: String,
        comment_id: String,
        comment_preview: String,
        community_id: String,
        recipient_id: String,
    },

    #[serde(rename = "notification.comment_replied")]
    CommentReplied {
        event_id: String,
        actor_id: String,
        actor_username: String,
        comment_id: String,
        comment_preview: String,
        parent_comment_id: String,
        post_id: String,
        community_id: String,
        recipient_id: String,
    },

    #[serde(rename = "notification.comment_liked")]
    CommentLiked {
        event_id: String,
        actor_id: String,
        actor_username: String,
        comment_id: String,
        comment_preview: String,
        post_id: String,
        community_id: String,
        recipient_id: String,
    },
}
