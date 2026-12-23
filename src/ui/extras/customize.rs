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
            .child(self.customize_chats(cx))
            .into_any_element()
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
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(card)
            .child(card_note(tr(keys::Q_EXTRAS_DOT_COMMANDS_LIST), cx))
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
