use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize,Debug)]
pub struct User {
    pub id: String,
    pub username: String,
    // pub avatar_url: Option<String>,
}
#[derive(Serialize, Deserialize,)]
pub struct InternalUserDtoBatchRequest {
	pub users: Vec<String>,
}