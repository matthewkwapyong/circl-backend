pub mod events;
pub mod inapp_events;

pub fn init_crypto_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}