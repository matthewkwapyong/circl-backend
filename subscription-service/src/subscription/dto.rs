#![allow(non_snake_case)]	
#![allow(dead_code)]
use serde::{Deserialize, Serialize};
#[derive(Deserialize, Serialize)]
pub struct IntitiateTransaction{
	pub community_id:String
}