// ws/connections.rs

use dashmap::DashMap;
use tokio::sync::mpsc;

pub type UserId = String;
pub type NotificationSender = mpsc::UnboundedSender<String>;

// global map of connected users
// user_id → sender channel
//
#[derive(Clone)]
pub struct Connections {
    inner: DashMap<UserId, NotificationSender>,
    pub ws_tokens: DashMap<String, UserId>,
}

impl Connections {
    pub fn new() -> Self {
        Self {
            inner: DashMap::new(),
            ws_tokens: DashMap::new(),
        }
    }

    pub fn insert(&self, user_id: &str, sender: NotificationSender) {
        self.inner.insert(user_id.to_string(), sender);
    }

    pub fn remove(&self, user_id: &str) {
        self.inner.remove(user_id);
    }

    pub fn send(&self, user_id: &str, message: &str) {
        println!("\n\n\n\n\n\n\n\n\n got a sent req");
        if let Some(sender) = self.inner.get(user_id) {
            sender.send(message.to_string()).ok();
        }
        // if user not connected, just skip
        // notification is already in DB, they will see it on next load
    }
}
