use anyhow::Result;
use librespot_core::{
    authentication::Credentials, cache::Cache, config::SessionConfig, session::Session,
};
use librespot_oauth::OAuthClientBuilder;

const SPOTIFY_CLIENT_ID: &str = "ea65c87c5ea949ee8d0e1d41a0eac128";
const SPOTIFY_REDIRECT_URI: &str = "http://127.0.0.1:8898/login";

pub struct Oauth;

impl Oauth {
    fn get_cache() -> Result<Cache> {
        let cache_dir = dirs::cache_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("sonora");

        let cache = Cache::new(Some(cache_dir.clone()), Some(cache_dir), None, None)?;
        Ok(cache)
    }

    fn get_session() -> Result<Session> {
        let cache = Self::get_cache()?;
        let session = Session::new(SessionConfig::default(), Some(cache.clone()));

        Ok(session)
    }

    pub async fn get_cached_session() -> Result<Option<Session>> {
        let cache = Self::get_cache()?;
        let session = Self::get_session()?;

        if let Some(cached_credentials) = cache.credentials() {
            if session.connect(cached_credentials, true).await.is_ok() {
                return Ok(Some(session));
            }
        }

        Ok(None)
    }

    pub async fn login() -> Result<Session> {
        let scopes = vec![
            "streaming",
            "user-read-playback-state",
            "user-modify-playback-state",
        ];

        let oauth_client = OAuthClientBuilder::new(SPOTIFY_CLIENT_ID, SPOTIFY_REDIRECT_URI, scopes)
            .open_in_browser()
            .build()?;

        let token = oauth_client.get_access_token_async().await?;
        let credentials = Credentials::with_access_token(token.access_token);

        let session = Self::get_session()?;
        session.connect(credentials, true).await?;

        Ok(session)
    }
}
