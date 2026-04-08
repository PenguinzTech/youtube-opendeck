use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static HTTP: LazyLock<Client> = LazyLock::new(Client::new);
const API_BASE: &str = "https://www.googleapis.com/youtube/v3";

#[derive(Debug)]
pub enum YouTubeApiError {
    Http(reqwest::Error),
    Api { status: u16, message: String },
}

impl From<reqwest::Error> for YouTubeApiError {
    fn from(err: reqwest::Error) -> Self {
        YouTubeApiError::Http(err)
    }
}

impl std::fmt::Display for YouTubeApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            YouTubeApiError::Http(e) => write!(f, "HTTP error: {}", e),
            YouTubeApiError::Api { status, message } => write!(f, "API error ({}): {}", status, message),
        }
    }
}

impl std::error::Error for YouTubeApiError {}

fn auth_headers(token: &str) -> reqwest::header::HeaderMap {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert("Authorization", format!("Bearer {}", token).parse().unwrap());
    headers
}

async fn check_response(response: reqwest::Response) -> Result<serde_json::Value, YouTubeApiError> {
    let status = response.status().as_u16();
    let body = response.text().await?;
    if status >= 200 && status < 300 {
        serde_json::from_str(&body).map_err(|_| YouTubeApiError::Api {
            status,
            message: "Failed to parse response".to_string(),
        })
    } else {
        let error_msg = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| {
                v.get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(|m| m.as_str())
                    .map(String::from)
            })
            .unwrap_or(body);
        Err(YouTubeApiError::Api { status, message: error_msg })
    }
}

// ============================================================================
// Response Types
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct LiveBroadcast {
    pub id: String,
    pub snippet: Option<LiveBroadcastSnippet>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveBroadcastSnippet {
    pub live_chat_id: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoLiveDetails {
    pub concurrent_viewers: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoResource {
    pub id: String,
    pub live_streaming_details: Option<VideoLiveDetails>,
}

// ============================================================================
// API Functions
// ============================================================================

/// Get the active live broadcast's liveChatId and video ID.
/// Returns (video_id, live_chat_id) or None if not live.
pub async fn get_active_broadcast(token: &str) -> Result<Option<(String, String)>, YouTubeApiError> {
    let url = format!(
        "{}/liveBroadcasts?part=snippet&broadcastStatus=active&broadcastType=all&mine=true",
        API_BASE
    );

    let response = HTTP.get(&url).headers(auth_headers(token)).send().await?;
    let body = check_response(response).await?;

    let items = body.get("items").and_then(|i| i.as_array());
    if let Some(items) = items {
        for item in items {
            let id = item.get("id").and_then(|i| i.as_str()).unwrap_or_default();
            let chat_id = item
                .get("snippet")
                .and_then(|s| s.get("liveChatId"))
                .and_then(|c| c.as_str());
            if let Some(chat_id) = chat_id {
                return Ok(Some((id.to_string(), chat_id.to_string())));
            }
        }
    }
    Ok(None)
}

/// Send a text message to a live chat.
pub async fn send_chat_message(
    token: &str,
    live_chat_id: &str,
    message: &str,
) -> Result<(), YouTubeApiError> {
    let url = format!("{}/liveChat/messages?part=snippet", API_BASE);
    let body = serde_json::json!({
        "snippet": {
            "liveChatId": live_chat_id,
            "type": "textMessageEvent",
            "textMessageDetails": {
                "messageText": message
            }
        }
    });

    let response = HTTP
        .post(&url)
        .headers(auth_headers(token))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;

    check_response(response).await?;
    Ok(())
}

/// Get concurrent viewer count for a live video.
/// Returns the viewer count or None if not available.
pub async fn get_viewer_count(token: &str, video_id: &str) -> Result<Option<u64>, YouTubeApiError> {
    let url = format!(
        "{}/videos?part=liveStreamingDetails&id={}",
        API_BASE, video_id
    );

    let response = HTTP.get(&url).headers(auth_headers(token)).send().await?;
    let body = check_response(response).await?;

    let viewers = body
        .get("items")
        .and_then(|i| i.as_array())
        .and_then(|items| items.first())
        .and_then(|item| item.get("liveStreamingDetails"))
        .and_then(|details| details.get("concurrentViewers"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<u64>().ok());

    Ok(viewers)
}

/// Insert an ad break (cuepoint) into the live broadcast.
pub async fn insert_cuepoint(
    token: &str,
    broadcast_id: &str,
) -> Result<(), YouTubeApiError> {
    let url = format!("{}/liveBroadcasts/cuepoint?id={}", API_BASE, broadcast_id);
    let body = serde_json::json!({
        "cueType": "cueTypeAd"
    });

    let response = HTTP
        .post(&url)
        .headers(auth_headers(token))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;

    check_response(response).await?;
    Ok(())
}

/// Ban a user from live chat.
/// `ban_duration_seconds`: None = permanent, Some(seconds) = temporary.
pub async fn ban_user(
    token: &str,
    live_chat_id: &str,
    channel_id: &str,
    ban_duration_seconds: Option<u64>,
) -> Result<(), YouTubeApiError> {
    let url = format!("{}/liveChat/bans?part=snippet", API_BASE);

    let ban_type = if ban_duration_seconds.is_some() {
        "temporary"
    } else {
        "permanent"
    };

    let mut snippet = serde_json::json!({
        "liveChatId": live_chat_id,
        "type": ban_type,
        "bannedUserDetails": {
            "channelId": channel_id
        }
    });

    if let Some(duration) = ban_duration_seconds {
        snippet["banDurationSeconds"] = serde_json::json!(duration);
    }

    let body = serde_json::json!({ "snippet": snippet });

    let response = HTTP
        .post(&url)
        .headers(auth_headers(token))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;

    check_response(response).await?;
    Ok(())
}

/// Remove a ban from live chat. Requires the ban ID.
pub async fn unban_user(token: &str, ban_id: &str) -> Result<(), YouTubeApiError> {
    let url = format!("{}/liveChat/bans?id={}", API_BASE, ban_id);

    let response = HTTP
        .delete(&url)
        .headers(auth_headers(token))
        .send()
        .await?;

    let status = response.status().as_u16();
    if status >= 200 && status < 300 {
        Ok(())
    } else {
        let body = response.text().await?;
        Err(YouTubeApiError::Api { status, message: body })
    }
}

/// Add a moderator to live chat.
pub async fn add_moderator(
    token: &str,
    live_chat_id: &str,
    channel_id: &str,
) -> Result<(), YouTubeApiError> {
    let url = format!("{}/liveChat/moderators?part=snippet", API_BASE);
    let body = serde_json::json!({
        "snippet": {
            "liveChatId": live_chat_id,
            "moderatorDetails": {
                "channelId": channel_id
            }
        }
    });

    let response = HTTP
        .post(&url)
        .headers(auth_headers(token))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;

    check_response(response).await?;
    Ok(())
}
