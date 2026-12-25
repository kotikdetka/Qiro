#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::ChatId;
use qiro::premium_limits::PremiumLimitKind;
use qiro::state::{
    InfoPanelTarget, ProfileChatsFetch, ProfileChatsKind, PublicChatsFetch, Session,
};
use qiro::telegram::client::copy_and_parse;
use qiro::telegram::envelope::CanPostStoryResult;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

register_demos![
    DemoSpec::ready(
        "ready-premium-limits",
        seed_premium_limits_session,
        "screenshot demo — Premium limit boxes and toasts (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_premium_limits),
];

pub(super) const SIMILAR_SOURCE_CHANNEL: i64 = -1_002_000_000_901;
const SIMILAR: [(i64, &str); 3] = [
    (-1_002_000_000_911, "Design Weekly"),
    (-1_002_000_000_912, "Rust Digest"),
    (-1_002_000_000_913, "Type Foundry"),
];
const SIMILAR_TOTAL: i32 = 14;

fn channel_json(id: i64, title: &str) -> String {
    let supergroup = -id - 1_000_000_000_000;
    format!(
        r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"{title}","type":{{"@type":"chatTypeSupergroup","supergroup_id":{supergroup},"is_channel":true}},"unread_count":0}}}}"#
    )
}

pub(super) fn seed_premium_limits_session(sink: Arc<MemorySink>) -> Session {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let mut session = crate::ui::demo::seed_ready_chats_session(sink);
    let seq = AtomicU64::new(session.last_seq);
    let channels = std::iter::once((SIMILAR_SOURCE_CHANNEL, "Qiro News")).chain(SIMILAR);
    for (id, title) in channels {
        if let Some(owned) = copy_and_parse(&channel_json(id, title), &seq, &dyn_sink) {
            session.apply(owned);
        }
    }
    let users = &mut session.users_state;
    users.profile_chat_lists.insert(
        (ProfileChatsKind::SimilarChats, SIMILAR_SOURCE_CHANNEL),
        ProfileChatsFetch::complete(SIMILAR.iter().map(|(id, _)| *id).collect()),
    );
    users
        .similar_chat_totals
        .insert(SIMILAR_SOURCE_CHANNEL, SIMILAR_TOTAL);
    if std::env::var_os("QIRO_DEMO_PREMIUM_ACCOUNT").is_some() {
        session.payments.premium_option = Some(true);
    }
    session
}

impl QiroApp {
    fn demo_premium_limits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let which = std::env::var("QIRO_DEMO_PREMIUM_LIMIT").unwrap_or_default();
        let kind = match which.as_str() {
            "stickers" => PremiumLimitKind::FavoriteStickers,
            "gifs" => PremiumLimitKind::SavedGifs,
            "similar" => PremiumLimitKind::SimilarChats,
            "speed" => PremiumLimitKind::DownloadSpeed,
            "channels" => {
                if let Some(session) = self.demo_session.as_mut() {
                    session.open_premium_limit(PremiumLimitKind::Channels, 0);
                    session.groups.group_type.inactive_chats = PublicChatsFetch::Loaded(
                        std::iter::once(SIMILAR_SOURCE_CHANNEL)
                            .chain(SIMILAR.iter().map(|(id, _)| *id))
                            .map(ChatId)
                            .collect(),
                    );
                }
                self.screen
                    .payments
                    .inactive_ticked
                    .extend(SIMILAR.iter().take(2).map(|(id, _)| ChatId(*id)));
                cx.notify();
                return;
            }
            "bots" => PremiumLimitKind::OwnedBots,
            "stories" => {
                self.open_story_composer(window, cx);
                let target = self.story_composer_target_chat();
                self.story_composer_after_check(
                    target,
                    Ok(CanPostStoryResult::WeeklyLimitExceeded {
                        retry_after: 2 * 86_400,
                    }),
                    cx,
                );
                return;
            }
            "similar-unlock" => {
                self.open_info_panel_target(
                    InfoPanelTarget::SimilarChannels(SIMILAR_SOURCE_CHANNEL),
                    window,
                    cx,
                );
                cx.notify();
                return;
            }
            _ => PremiumLimitKind::SavedPins,
        };
        self.show_premium_limit(kind, 0, cx);
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "limit_demo_tests.rs"]
mod tests;
