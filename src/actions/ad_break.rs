use crate::auth::get_valid_token;
use crate::settings::EmptySettings;
use crate::youtube_api;
use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde_json::Value;

pub struct AdBreakAction;

#[async_trait]
impl Action for AdBreakAction {
    type Settings = EmptySettings;
    const UUID: &'static str = "io.pngz.youtube.adbreak";

    async fn will_appear(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
        if let Some(img) = settings.button_image.as_deref().filter(|s| !s.is_empty()) {
            crate::auth_handler::set_button_image(instance, Some(img)).await?;
        }
        let label = settings.button_label.as_deref();
        if label.map(|l| l.is_empty()).unwrap_or(true) {
            crate::auth_handler::set_bold_title(instance, Some("Ad Break")).await?;
        } else {
            crate::auth_handler::restore_title(instance, label).await?;
        }
        Ok(())
    }

    async fn key_down(&self, instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
        match get_valid_token().await {
            Some((token, _)) => {
                match youtube_api::get_active_broadcast(&token).await {
                    Ok(Some((vid, _))) => {
                        match youtube_api::insert_cuepoint(&token, &vid).await {
                            Ok(_) => instance.show_ok().await?,
                            Err(e) => { log::error!("insert_cuepoint failed: {}", e); instance.show_alert().await?; }
                        }
                    }
                    Ok(None) => { log::warn!("No active broadcast for ad break"); instance.show_alert().await?; }
                    Err(e) => { log::error!("get_active_broadcast failed: {}", e); instance.show_alert().await?; }
                }
            }
            None => instance.show_alert().await?,
        }
        Ok(())
    }

    async fn send_to_plugin(&self, instance: &Instance, _settings: &Self::Settings, payload: &Value) -> OpenActionResult<()> {
        crate::auth_handler::handle_auth_message(instance, payload).await
    }
}
