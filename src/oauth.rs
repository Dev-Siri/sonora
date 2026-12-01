use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use keyring::Entry;
use librespot_oauth::{OAuthClient, OAuthClientBuilder, OAuthToken};
use tokio::sync::Mutex;

const SPOTIFY_CLIENT_ID: &str = "ea65c87c5ea949ee8d0e1d41a0eac128";
const SPOTIFY_REDIRECT_URI: &str = "http://127.0.0.1:8898/login";

const KEYCHAIN_SERVICE: &str = "dev.sonora.spotify";
const KEYCHAIN_ACCOUNT: &str = "refresh-token";

// Refresh slightly before the actual expiry.
const TOKEN_REFRESH_MARGIN: Duration = Duration::from_secs(60);

const SCOPES: &[&str] = &[
    "user-read-playback-state",
    "user-read-currently-playing",
    "user-modify-playback-state",
];

pub struct Oauth {
    token: Mutex<Option<OAuthToken>>,
}

impl Oauth {
    pub fn new() -> Self {
        Self {
            token: Mutex::new(None),
        }
    }

    fn keychain() -> Result<Entry> {
        Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).context("Failed to access macOS Keychain")
    }

    fn oauth_client() -> Result<OAuthClient> {
        OAuthClientBuilder::new(SPOTIFY_CLIENT_ID, SPOTIFY_REDIRECT_URI, SCOPES.to_vec())
            .open_in_browser()
            .build()
            .context("Failed to initialize Spotify OAuth client")
    }

    fn save_refresh_token(refresh_token: &str) -> Result<()> {
        if refresh_token.is_empty() {
            return Ok(());
        }

        Self::keychain()?
            .set_password(refresh_token)
            .context("Failed to save Spotify refresh token to Keychain")
    }

    fn read_refresh_token() -> Result<Option<String>> {
        match Self::keychain()?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error).context("Failed to read Spotify refresh token"),
        }
    }

    fn delete_refresh_token() -> Result<()> {
        match Self::keychain()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error).context("Failed to delete Spotify refresh token"),
        }
    }

    fn is_valid(token: &OAuthToken) -> bool {
        token.expires_at > Instant::now() + TOKEN_REFRESH_MARGIN
    }

    /// Returns the in-memory token if valid, otherwise refreshes it
    /// using the refresh token stored in Keychain.
    ///
    /// Returns None when the user has never logged in or has logged out.
    pub async fn get_cached_token(&self) -> Result<Option<OAuthToken>> {
        let mut current = self.token.lock().await;

        // Reuse the current access token while it is still valid.
        if let Some(token) = current.as_ref() {
            if Self::is_valid(token) {
                return Ok(Some(token.clone()));
            }
        }

        let Some(refresh_token) = Self::read_refresh_token()? else {
            *current = None;
            return Ok(None);
        };

        let client = Self::oauth_client()?;

        let mut token = client
            .refresh_token_async(&refresh_token)
            .await
            .context("Failed to refresh Spotify access token")?;

        if token.refresh_token.is_empty() {
            token.refresh_token = refresh_token;
        } else {
            Self::save_refresh_token(&token.refresh_token)?;
        }

        *current = Some(token.clone());

        Ok(Some(token))
    }

    /// Starts browser-based OAuth login and persists the refresh token.
    pub async fn login(&self) -> Result<OAuthToken> {
        let client = Self::oauth_client()?;

        let token = client
            .get_access_token_async()
            .await
            .context("Spotify login failed")?;

        Self::save_refresh_token(&token.refresh_token)?;

        *self.token.lock().await = Some(token.clone());

        Ok(token)
    }

    pub async fn logout(&self) -> Result<()> {
        Self::delete_refresh_token()?;

        *self.token.lock().await = None;

        Ok(())
    }

    pub fn to_spotify(&self, token: &OAuthToken) -> rspotify::AuthCodeSpotify {
        use chrono::{TimeDelta, Utc};
        use std::collections::HashSet;

        let expires_in = token.expires_at.saturating_duration_since(Instant::now());

        let spotify_token = rspotify::Token {
            access_token: token.access_token.clone(),
            refresh_token: Some(token.refresh_token.clone()),
            expires_at: Some(
                Utc::now() + TimeDelta::from_std(expires_in).unwrap_or(TimeDelta::zero()),
            ),
            expires_in: TimeDelta::from_std(expires_in).unwrap_or(TimeDelta::zero()),
            scopes: token.scopes.iter().cloned().collect::<HashSet<String>>(),
        };

        rspotify::AuthCodeSpotify::from_token(spotify_token)
    }
}

impl Default for Oauth {
    fn default() -> Self {
        Self::new()
    }
}
