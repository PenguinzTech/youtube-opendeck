use crate::auth::get_valid_token;
use crate::settings::UnbanUserSettings;
use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde_json::Value;

pub struct UnbanUserAction;

#[async_trait]
impl Action for UnbanUserAction {
    type Settings = UnbanUserSettings;
    const UUID: &'static str = "dev.penguin.youtube.unbanuser";

    async fn will_appear(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
        if let Some(l) = &settings.button_label { crate::auth_handler::set_bold_title(instance, Some(l.as_str())).await?; }
        Ok(())
    }

    async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
        if settings.target_channel_id.is_empty() {
            instance.show_alert().await?;
            return Ok(());
        }
        match get_valid_token().await {
            Some((token, _)) => {
                match crate::youtube_api::unban_user(&token, &settings.target_channel_id).await {
                    Ok(_) => instance.show_ok().await?,
                    Err(e) => { log::error!("unban_user failed: {}", e); instance.show_alert().await?; }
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
