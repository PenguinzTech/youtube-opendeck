mod auth;
mod auth_handler;
mod global_handler;
mod settings;
mod youtube_api;
mod actions;

use openaction::{OpenActionResult, register_action, run};
use openaction::global_events::set_global_event_handler;
use global_handler::YouTubeGlobalHandler;
use simplelog::{Config, LevelFilter, TermLogger, TerminalMode, ColorChoice};

use crate::actions::{
    setup::SetupAction,
    chat_message::ChatMessageAction,
    viewer_count::ViewerCountAction,
    ad_break::AdBreakAction,
    ban_user::BanUserAction,
    unban_user::UnbanUserAction,
    add_moderator::AddModeratorAction,
};

#[tokio::main]
async fn main() -> OpenActionResult<()> {
    let _ = TermLogger::init(
        LevelFilter::Info,
        Config::default(),
        TerminalMode::Mixed,
        ColorChoice::Auto,
    );

    set_global_event_handler(Box::leak(Box::new(YouTubeGlobalHandler)));

    register_action(SetupAction).await;
    register_action(ChatMessageAction).await;
    register_action(ViewerCountAction).await;
    register_action(AdBreakAction).await;
    register_action(BanUserAction).await;
    register_action(UnbanUserAction).await;
    register_action(AddModeratorAction).await;

    run(std::env::args().collect()).await
}
