use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use tokio::sync::RwLock;

pub const BUTTON_LABEL_MAX: usize = 10;

pub static TITLE_CACHE: LazyLock<RwLock<std::collections::HashMap<String, String>>> =
    LazyLock::new(|| RwLock::new(std::collections::HashMap::new()));

pub async fn cache_title(instance_id: &str, title: &str) {
    TITLE_CACHE.write().await.insert(instance_id.to_string(), title.to_string());
}

pub async fn get_cached_title(instance_id: &str) -> Option<String> {
    TITLE_CACHE.read().await.get(instance_id).cloned()
}

/// Global plugin settings persisted in OpenDeck
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct GlobalSettings {
    /// Google OAuth2 Client ID
    pub client_id: String,
    /// Google OAuth2 Client Secret
    pub client_secret: String,
    /// OAuth2 access token
    pub access_token: Option<String>,
    /// OAuth2 refresh token
    pub refresh_token: Option<String>,
    /// Unix timestamp when access_token expires
    pub token_expires_at: Option<i64>,
    /// YouTube channel ID
    pub channel_id: Option<String>,
    /// YouTube channel title (for display)
    pub channel_title: Option<String>,
}

impl GlobalSettings {
    pub fn is_authenticated(&self) -> bool {
        self.access_token.is_some()
            && self.channel_id.is_some()
            && !self.client_id.is_empty()
    }
}

pub static SETTINGS: LazyLock<RwLock<GlobalSettings>> =
    LazyLock::new(|| RwLock::new(GlobalSettings::default()));

pub async fn save_settings(settings: GlobalSettings) -> openaction::OpenActionResult<()> {
    *SETTINGS.write().await = settings.clone();
    openaction::set_global_settings(&settings).await
}

pub async fn read_settings() -> GlobalSettings {
    SETTINGS.read().await.clone()
}

/// Settings for Send Chat Message action
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ChatMessageSettings {
    pub message: String,
    #[serde(default)]
    pub button_label: Option<String>,
    #[serde(default)]
    pub button_image: Option<String>,
}

/// Settings for Ban User action
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BanUserSettings {
    pub target_channel_id: String,
    #[serde(default)]
    pub ban_duration_seconds: Option<u64>,
    #[serde(default)]
    pub button_label: Option<String>,
    #[serde(default)]
    pub button_image: Option<String>,
}

/// Settings for Unban User action
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct UnbanUserSettings {
    pub target_channel_id: String,
    #[serde(default)]
    pub button_label: Option<String>,
    #[serde(default)]
    pub button_image: Option<String>,
}

/// Settings for Add Moderator action
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AddModeratorSettings {
    pub target_channel_id: String,
    #[serde(default)]
    pub button_label: Option<String>,
    #[serde(default)]
    pub button_image: Option<String>,
}

/// Settings for actions with no configuration (viewer_count, ad_break)
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct EmptySettings {
    #[serde(default)]
    pub button_label: Option<String>,
    #[serde(default)]
    pub button_image: Option<String>,
}
