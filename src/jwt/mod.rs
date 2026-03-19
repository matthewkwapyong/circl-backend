use serde::{Serialize,Deserialize};

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    emai: String,
    exp: usize,
}