use std::error::Error;

use crate::auth::error::AuthError;
use anyhow::Ok;
use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointNotSet, EndpointSet,
    RedirectUrl, Scope, TokenResponse, TokenUrl,
};
type BasicClient = oauth2::basic::BasicClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointSet,
>;

pub fn google_oauth_client() -> Result<BasicClient, anyhow::Error> {
    let client_id =
        ClientId::new(std::env::var("GOOGLE_CLIENT_ID").expect("GOOGLE_CLIENT_ID missing"));

    let client_secret = ClientSecret::new(
        std::env::var("GOOGLE_CLIENT_SECRET").expect("GOOGLE_CLIENT_SECRET missing"),
    );

    let auth_url =
        AuthUrl::new("https://accounts.google.com/o/oauth2/v2/auth".to_string()).unwrap();

    let token_url = TokenUrl::new("https://oauth2.googleapis.com/token".to_string()).unwrap();

    let redirect_url = RedirectUrl::new(
        std::env::var("GOOGLE_REDIRECT_URL").expect("GOOGLE_REDIRECT_URL missing"),
    )
    .unwrap();

    Ok(oauth2::basic::BasicClient::new(client_id)
        .set_client_secret(client_secret)
        .set_auth_uri(auth_url)
        .set_token_uri(token_url)
        .set_redirect_uri(redirect_url))
}
