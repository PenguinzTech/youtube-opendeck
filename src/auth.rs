use crate::settings::{read_settings, save_settings};
use chrono::Utc;
use reqwest::Client;
use serde::Deserialize;
use std::time::Duration;
use tokio::time::sleep;

/// YouTube API requires the `youtube` scope for full live streaming management.
/// Device code flow only supports a limited set of scopes.
pub const SCOPES: &str = "https://www.googleapis.com/auth/youtube";

#[derive(Deserialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_url: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<i64>,
    #[serde(default)]
    pub token_type: Option<String>,
}

#[derive(Deserialize)]
struct ChannelListResponse {
    items: Option<Vec<ChannelItem>>,
}

#[derive(Deserialize)]
struct ChannelItem {
    id: String,
    snippet: Option<ChannelSnippet>,
}

#[derive(Deserialize)]
struct ChannelSnippet {
    title: Option<String>,
}

#[derive(Debug)]
pub enum AuthError {
    Http(reqwest::Error),
    Api(String),
    Expired,
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::Http(e) => write!(f, "HTTP error: {}", e),
            AuthError::Api(msg) => write!(f, "API error: {}", msg),
            AuthError::Expired => write!(f, "Device code expired"),
        }
    }
}

impl std::error::Error for AuthError {}

impl From<reqwest::Error> for AuthError {
    fn from(err: reqwest::Error) -> Self {
        AuthError::Http(err)
    }
}

/// Start the device code flow with Google.
pub async fn start_device_flow(client_id: &str) -> Result<DeviceCodeResponse, AuthError> {
    let client = Client::new();
    let params = [
        ("client_id", client_id),
        ("scope", SCOPES),
    ];

    let response = client
        .post("https://oauth2.googleapis.com/device/code")
        .form(&params)
        .send()
        .await?;

    if !response.status().is_success() {
        let error_text = response.text().await.unwrap_or_default();
        return Err(AuthError::Api(format!("Failed to start device flow: {}", error_text)));
    }

    let dcr: DeviceCodeResponse = response.json().await?;
    Ok(dcr)
}

/// Poll Google's token endpoint until the user authorizes or the code expires.
pub async fn poll_for_token(
    client_id: &str,
    client_secret: &str,
    device_code: &str,
    interval: u64,
    expires_in: u64,
) -> Result<TokenResponse, AuthError> {
    let client = Client::new();
    let start_time = Utc::now().timestamp() as u64;
    let mut current_interval = interval;

    loop {
        let elapsed = Utc::now().timestamp() as u64 - start_time;
        if elapsed >= expires_in {
            return Err(AuthError::Expired);
        }

        sleep(Duration::from_secs(current_interval)).await;

        let params = [
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("device_code", device_code),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ];

        let response = client
            .post("https://oauth2.googleapis.com/token")
            .form(&params)
            .send()
            .await?;

        if response.status().is_success() {
            let token: TokenResponse = response.json().await?;
            return Ok(token);
        }

        let error_body: serde_json::Value = match response.json().await {
            Ok(body) => body,
            Err(_) => return Err(AuthError::Api("Failed to parse error response".to_string())),
        };

        let error_code = error_body
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("");

        match error_code {
            "authorization_pending" => continue,
            "slow_down" => {
                current_interval += 5;
                continue;
            }
            "expired_token" => return Err(AuthError::Expired),
            "access_denied" => return Err(AuthError::Api("Access denied by user".to_string())),
            _ => {
                let desc = error_body
                    .get("error_description")
                    .and_then(|d| d.as_str())
                    .unwrap_or(error_code);
                return Err(AuthError::Api(format!("{} — {}", error_code, desc)));
            }
        }
    }
}

/// Refresh an expired access token.
pub async fn refresh_access_token(client_id: &str, client_secret: &str, refresh_token: &str) -> Result<TokenResponse, AuthError> {
    let client = Client::new();
    let params = [
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
    ];

    let response = client
        .post("https://oauth2.googleapis.com/token")
        .form(&params)
        .send()
        .await?;

    if !response.status().is_success() {
        let error_text = response.text().await.unwrap_or_default();
        return Err(AuthError::Api(format!("Failed to refresh token: {}", error_text)));
    }

    let token: TokenResponse = response.json().await?;
    Ok(token)
}

/// After obtaining a token, fetch the user's YouTube channel info and store everything.
pub async fn store_token(token: TokenResponse) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Fetch channel info
    let client = Client::new();
    let resp = client
        .get("https://www.googleapis.com/youtube/v3/channels?part=snippet&mine=true")
        .header("Authorization", format!("Bearer {}", token.access_token))
        .send()
        .await?;

    let channel_list: ChannelListResponse = resp.json().await?;
    let (channel_id, channel_title) = channel_list
        .items
        .and_then(|items| items.into_iter().next())
        .map(|ch| {
            let title = ch.snippet.and_then(|s| s.title).unwrap_or_default();
            (ch.id, title)
        })
        .unwrap_or_default();

    let expires_at = Utc::now().timestamp() + token.expires_in.unwrap_or(3600);
    let mut settings = read_settings().await;
    settings.access_token = Some(token.access_token);
    settings.refresh_token = token.refresh_token.or(settings.refresh_token);
    settings.token_expires_at = Some(expires_at);
    settings.channel_id = Some(channel_id);
    settings.channel_title = Some(channel_title);
    save_settings(settings).await?;
    Ok(())
}

/// Get a valid (non-expired) access token, refreshing if needed.
/// Returns (access_token, channel_id) if authenticated, None otherwise.
pub async fn get_valid_token() -> Option<(String, String)> {
    let settings = read_settings().await;
    if !settings.is_authenticated() {
        return None;
    }

    let access_token = settings.access_token.clone()?;
    let channel_id = settings.channel_id.clone()?;
    let client_id = settings.client_id.clone();
    let client_secret = settings.client_secret.clone();

    let now = Utc::now().timestamp();
    if let Some(expires_at) = settings.token_expires_at {
        if expires_at - now < 60 {
            if let Some(rt) = settings.refresh_token.clone() {
                match refresh_access_token(&client_id, &client_secret, &rt).await {
                    Ok(new_token) => {
                        let new_expires_at = Utc::now().timestamp() + new_token.expires_in.unwrap_or(3600);
                        let mut updated = settings.clone();
                        updated.access_token = Some(new_token.access_token.clone());
                        if new_token.refresh_token.is_some() {
                            updated.refresh_token = new_token.refresh_token;
                        }
                        updated.token_expires_at = Some(new_expires_at);
                        let _ = save_settings(updated).await;
                        return Some((new_token.access_token, channel_id));
                    }
                    Err(_) => return None,
                }
            }
        }
    }

    Some((access_token, channel_id))
}
