//! «Настройки Qiro» → «Кастомизация»: mokaGram's `CustomizeBox`
//! (`mokagram_settings_box.cpp`, page "look"): its working switches in
//! cards under grey upper-case headings. As in mokaGram, it holds only what
//! has no page of its own: Ghost is on Privacy, the message switches on Chats
//! (`PageOfGroup`). Only switches Qiro carries out.
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use super::super::settings_window::SubPage;
use super::super::settings_window::rows::{card_note, switch_row_icon};
use gpui_kit::assets::IconName;
use gpui_kit::*;
use qiro::lang::{keys, tr};

impl QiroApp {
    /// One page, one card per category: with one switch each, mokaGram's
    /// category chips would open near-empty tabs.
    pub(in crate::ui) fn extras_customize_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(crate::ui::settings_window::rows::CARD_GAP))
            .child(self.customize_look(cx))
            .child(self.customize_music(cx))
            .child(self.customize_chats(cx))
            .into_any_element()
    }

    /// «Музыка»: what the full-screen player shows.
    fn customize_music(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let trending = switch_row_icon(
            "customize-hide-trending",
            Some(IconName::TrendingUp),
            tr(keys::Q_EXTRAS_HIDE_TRENDING),
            Some(tr(keys::Q_EXTRAS_HIDE_TRENDING_ABOUT)),
            self.chat_prefs.hide_trending,
            Some(super::default_of(|c, on| c.hide_trending = on)),
            cx.listener(|this, &on, _, cx| {
                this.set_chat_prefs(cx, |c| c.hide_trending = on);
                this.rebuild_music(cx);
            }),
            cx,
        );
        let comments = switch_row_icon(
            "customize-track-comments",
            Some(IconName::MessageCircle),
            tr(keys::Q_EXTRAS_TRACK_COMMENTS),
            Some(tr(keys::Q_EXTRAS_TRACK_COMMENTS_ABOUT)),
            self.chat_prefs.track_comments,
            Some(super::default_of(|c, on| c.track_comments = on)),
            cx.listener(|this, &on, _, cx| this.set_chat_prefs(cx, |c| c.track_comments = on)),
            cx,
        );
        let island = switch_row_icon(
            "customize-player-island",
            Some(IconName::Music),
            tr(keys::Q_EXTRAS_PLAYER_ISLAND),
            Some(tr(keys::Q_EXTRAS_PLAYER_ISLAND_ABOUT)),
            self.chat_prefs.player_island,
            Some(super::default_of(|c, on| c.player_island = on)),
            cx.listener(|this, &on, _, cx| this.set_chat_prefs(cx, |c| c.player_island = on)),
            cx,
        );
        let autoplay = switch_row_icon(
            "customize-autoplay-next",
            Some(IconName::ListMusic),
            tr(keys::Q_EXTRAS_AUTOPLAY_NEXT),
            Some(tr(keys::Q_EXTRAS_AUTOPLAY_NEXT_ABOUT)),
            self.chat_prefs.autoplay_next,
            Some(super::default_of(|c, on| c.autoplay_next = on)),
            cx.listener(|this, &on, _, cx| this.set_chat_prefs(cx, |c| c.autoplay_next = on)),
            cx,
        );
        self.pref_group(
            "customize-reset-music",
            keys::Q_MEDIA_SHARED_TAB_MUSIC,
            vec![island, autoplay, trending, comments],
            &[
                |c, on| c.player_island = on,
                |c, on| c.autoplay_next = on,
                |c, on| c.hide_trending = on,
                |c, on| c.track_comments = on,
            ],
            cx,
        )
    }

    /// «Чаты»: the dot commands (mokaGram `commands.enabled`).
    fn customize_chats(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let row = switch_row_icon(
            "customize-dot-commands",
            Some(IconName::Terminal),
            tr(keys::Q_EXTRAS_DOT_COMMANDS),
            Some(tr(keys::Q_EXTRAS_DOT_COMMANDS_ABOUT)),
            self.chat_prefs.commands.enabled,
            Some(super::default_of(|c, on| c.commands.enabled = on)),
            cx.listener(|this, &on, _, cx| this.set_chat_prefs(cx, |c| c.commands.enabled = on)),
            cx,
        );
        let card = self.pref_group(
            "customize-reset-commands",
            keys::Q_EXTRAS_COMMANDS,
            vec![row],
            &[|c, on| c.commands.enabled = on],
            cx,
        );
        let row = switch_row_icon(
            "customize-link-downloads",
            Some(IconName::Download),
            tr(keys::Q_EXTRAS_LINK_DOWNLOADS),
            Some(tr(keys::Q_EXTRAS_LINK_DOWNLOADS_ABOUT)),
            self.chat_prefs.link_downloads,
            Some(super::default_of(|c, on| c.link_downloads = on)),
            cx.listener(|this, &on, _, cx| this.set_chat_prefs(cx, |c| c.link_downloads = on)),
            cx,
        );
        let links = self.pref_group(
            "customize-reset-links",
            keys::Q_EXTRAS_LINKS,
            vec![row],
            &[|c, on| c.link_downloads = on],
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(card)
            .child(card_note(tr(keys::Q_EXTRAS_DOT_COMMANDS_LIST), cx))
            .child(links)
            .child(card_note(tr(keys::Q_EXTRAS_LINK_ABOUT), cx))
            .into_any_element()
    }

    /// «Внешний вид»: the stories strip (mokaGram `look.hide_stories`).
    fn customize_look(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let row = switch_row_icon(
            "customize-hide-stories",
            Some(IconName::EyeOff),
            tr(keys::Q_EXTRAS_HIDE_STORIES_STRIP),
            Some(tr(keys::Q_EXTRAS_HIDE_STORIES_ABOUT)),
            self.chat_prefs.chats.hide_stories,
            Some(super::default_of(|c, on| c.chats.hide_stories = on)),
            cx.listener(|this, &on, _, cx| this.set_chat_prefs(cx, |c| c.chats.hide_stories = on)),
            cx,
        );
        self.pref_group(
            "customize-reset-chat-list",
            keys::Q_EXTRAS_LOOK_CHAT_LIST,
            vec![row],
            &[|c, on| c.chats.hide_stories = on],
            cx,
        )
    }
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-customize").setup(
        |app, _, cx| {
            app.open_settings(None, cx);
            app.show_settings_sub(SubPage::ExtrasCustomize, cx);
        }
    ),
];
