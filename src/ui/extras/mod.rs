//! Qiro-only pages (`docs/qiro-parity.md`, package E). The rules
//! live in `qiro::extras`; this draws them and drives Private mode.
#![deny(clippy::indexing_slicing)]

pub(in crate::ui) mod message_info;
pub(in crate::ui) mod pages;

use super::QiroApp;
use super::settings_window::rows::{card_note, group, link_row_tinted, switch_row};
use gpui_kit::assets::IconName;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::extras::{LOCK_ROWS, LockAction, RuleState};
use qiro::privacy::PrivacyKeyState;

fn rule_state(state: Option<&PrivacyKeyState>) -> RuleState {
    match state {
        None => RuleState::Absent,
        Some(PrivacyKeyState::Loading { .. } | PrivacyKeyState::Saving { .. }) => RuleState::Busy,
        Some(PrivacyKeyState::Ready(detail)) => {
            detail.who.map_or(RuleState::Gone, RuleState::Ready)
        }
        Some(_) => RuleState::Gone,
    }
}

/// A card with a note under it, as Qiro's `sectionNote`.
fn noted(card: AnyElement, note: &'static str, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(card)
        .child(card_note(note, cx))
        .into_any_element()
}

impl QiroApp {
    /// The signed-in account's key for Private mode.
    fn extras_account(&self) -> Option<String> {
        self.live
            .as_ref()
            .and_then(|live| live.driver.session.my_user_id)
            .map(|id| id.to_string())
    }

    pub(in crate::ui) fn private_mode_on(&self) -> bool {
        self.extras_account()
            .is_some_and(|a| self.chat_prefs.private_mode.locked.contains(&a))
    }

    pub(in crate::ui) fn set_private_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(account) = self.extras_account() else {
            return;
        };
        self.set_chat_prefs(cx, |c| c.private_mode.set_locked(&account, on));
        self.drive_private_mode(cx);
    }

    /// Change the rules Private mode still owes this account: fetch what
    /// is not loaded, then set each rule once. Run on every poll.
    pub(in crate::ui) fn drive_private_mode(&mut self, cx: &mut Context<Self>) {
        let Some(account) = self.extras_account() else {
            return;
        };
        if !self.chat_prefs.private_mode.pending.contains(&account) {
            return;
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let mut prefs = self.chat_prefs.private_mode.clone();
        let privacy = &live.driver.session.settings.privacy;
        let actions = prefs
            .step(&account, |key| rule_state(privacy.get(&key)))
            .unwrap_or_default();
        for action in actions {
            match action {
                LockAction::Fetch(key) => {
                    let _ = live.driver.fetch_privacy_rules(key);
                }
                LockAction::Set(key, who) => {
                    let detail = live
                        .driver
                        .session
                        .settings
                        .privacy
                        .get(&key)
                        .and_then(PrivacyKeyState::editable_detail)
                        .map(|d| d.with_base(who));
                    if let Some(detail) = detail {
                        let _ = live.driver.set_privacy_rules(key, detail);
                    }
                }
            }
        }
        if prefs != self.chat_prefs.private_mode {
            self.set_chat_prefs(cx, |c| c.private_mode = prefs);
        }
    }

    /// Settings → "Qiro Settings": one row per section, in Qiro's
    /// order (`settings_main.cpp` `QiroSettings`), only the sections
    /// Qiro can do for real. Each opens its own page or box.
    pub(in crate::ui) fn extras_settings_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // Qiro's tile colours (the iOS palette its section rows use).
        let section = |id: &'static str,
                       icon,
                       tint: u32,
                       title,
                       open: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            link_row_tinted(
                id,
                Some(icon),
                Some(rgb(tint).into()),
                title,
                None,
                cx.listener(move |this, _, window, cx| open(this, window, cx)),
                cx,
            )
        };
        let sections = vec![
            section(
                "extras-plugins",
                IconName::LayoutDashboard,
                0xFF9F0A,
                tr(keys::Q_EXTRAS_PLUGINS),
                |this, _, cx| this.open_extras_page(pages::ExtrasPage::Plugins, cx),
            ),
            section(
                "extras-privacy",
                IconName::Lock,
                0x8E8E93,
                tr(keys::Q_EXTRAS_PRIVACY),
                |this, _, cx| {
                    this.show_settings_sub(super::settings_window::SubPage::ExtrasPrivacy, cx)
                },
            ),
            section(
                "extras-chats",
                IconName::MessageSquare,
                0x34C759,
                tr(keys::Q_EXTRAS_CHATS),
                |this, _, cx| {
                    this.show_settings_sub(super::settings_window::SubPage::ExtrasChats, cx)
                },
            ),
            section(
                "extras-music",
                IconName::Music,
                0x5856D6,
                tr(keys::Q_EXTRAS_MUSIC),
                |this, window, cx| this.open_extras_music(window, cx),
            ),
        ];
        group(None, sections).into_any_element()
    }

    /// "Qiro Settings" → Privacy: Ghost and Private mode, each card with
    /// a note on what it does.
    pub(in crate::ui) fn extras_privacy_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let ghost = self.chat_prefs.ghost;
        let mut ghost_rows = vec![switch_row(
            "extras-ghost",
            tr(keys::Q_EXTRAS_GHOST),
            Some(tr(keys::Q_EXTRAS_GHOST_ABOUT)),
            ghost.enabled,
            cx.listener(|this, &on, _, cx| this.set_chat_prefs(cx, |c| c.ghost.enabled = on)),
            cx,
        )];
        if ghost.enabled {
            ghost_rows.extend([
                switch_row(
                    "extras-ghost-read",
                    tr(keys::Q_EXTRAS_GHOST_READ),
                    Some(tr(keys::Q_EXTRAS_GHOST_READ_ABOUT)),
                    ghost.read,
                    cx.listener(|this, &on, _, cx| this.set_chat_prefs(cx, |c| c.ghost.read = on)),
                    cx,
                ),
                switch_row(
                    "extras-ghost-online",
                    tr(keys::Q_EXTRAS_GHOST_ONLINE),
                    Some(tr(keys::Q_EXTRAS_GHOST_ONLINE_ABOUT)),
                    ghost.online,
                    cx.listener(|this, &on, _, cx| {
                        this.set_chat_prefs(cx, |c| c.ghost.online = on)
                    }),
                    cx,
                ),
                switch_row(
                    "extras-ghost-typing",
                    tr(keys::Q_EXTRAS_GHOST_TYPING),
                    Some(tr(keys::Q_EXTRAS_GHOST_TYPING_ABOUT)),
                    ghost.typing,
                    cx.listener(|this, &on, _, cx| {
                        this.set_chat_prefs(cx, |c| c.ghost.typing = on)
                    }),
                    cx,
                ),
            ]);
        }
        let locked = self.private_mode_on();
        let mut lock_rows = vec![switch_row(
            "extras-private-mode",
            tr(keys::Q_EXTRAS_PRIVATE_MODE),
            Some(tr(keys::Q_EXTRAS_PRIVATE_MODE_ABOUT)),
            locked,
            cx.listener(|this, &on, _, cx| this.set_private_mode(on, cx)),
            cx,
        )];
        lock_rows.extend(LOCK_ROWS.iter().map(|row| {
            let key = row.key;
            switch_row(
                SharedString::from(format!("extras-lock-{}", key.td_type())),
                tr(row.title),
                None,
                self.chat_prefs.private_mode.is_picked(row),
                cx.listener(move |this, &on, _, cx| {
                    this.set_chat_prefs(cx, |c| c.private_mode.set_picked(key, on))
                }),
                cx,
            )
        }));
        div()
            .flex()
            .flex_col()
            .gap(px(super::settings_window::rows::CARD_GAP))
            .child(noted(
                group(Some(tr(keys::Q_EXTRAS_GHOST)), ghost_rows).into_any_element(),
                tr(keys::Q_EXTRAS_GHOST_NOTE),
                cx,
            ))
            .child(noted(
                group(Some(tr(keys::Q_EXTRAS_PRIVATE_MODE)), lock_rows).into_any_element(),
                tr(keys::Q_EXTRAS_PRIVATE_MODE_NOTE),
                cx,
            ))
            .into_any_element()
    }

    /// "Qiro Settings" → Chats: Qiro's Chats switches Qiro does for
    /// real, under Qiro's own section titles.
    pub(in crate::ui) fn extras_chats_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let chats = self.chat_prefs.chats;
        type Set = fn(&mut qiro::extras::ChatsPrefs, bool);
        let mut row = |id: &'static str, title, about, value: bool, set: Set| {
            switch_row(
                id,
                tr(title),
                Some(tr(about)),
                value,
                cx.listener(move |this, &on, _, cx| {
                    this.set_chat_prefs(cx, |c| set(&mut c.chats, on))
                }),
                cx,
            )
        };
        let messages = vec![
            row(
                "extras-short-edited",
                keys::Q_EXTRAS_SHORT_EDITED,
                keys::Q_EXTRAS_SHORT_EDITED_ABOUT,
                chats.short_edited,
                |c, on| c.short_edited = on,
            ),
            row(
                "extras-reveal-spoilers",
                keys::Q_EXTRAS_REVEAL_SPOILERS,
                keys::Q_EXTRAS_REVEAL_SPOILERS_ABOUT,
                chats.reveal_spoilers,
                |c, on| c.reveal_spoilers = on,
            ),
        ];
        let time = vec![row(
            "extras-show-seconds",
            keys::Q_EXTRAS_SHOW_SECONDS,
            keys::Q_EXTRAS_SHOW_SECONDS_ABOUT,
            chats.show_seconds,
            |c, on| c.show_seconds = on,
        )];
        let ads = vec![row(
            "extras-hide-sponsored",
            keys::Q_EXTRAS_HIDE_SPONSORED,
            keys::Q_EXTRAS_HIDE_SPONSORED_ABOUT,
            chats.hide_sponsored,
            |c, on| c.hide_sponsored = on,
        )];
        div()
            .flex()
            .flex_col()
            .gap(px(super::settings_window::rows::CARD_GAP))
            .child(group(Some(tr(keys::Q_EXTRAS_CHATS_MESSAGES)), messages))
            .child(group(Some(tr(keys::Q_EXTRAS_CHATS_TIME)), time))
            .child(group(Some(tr(keys::Q_EXTRAS_CHATS_ADS)), ads))
            .into_any_element()
    }
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-settings").setup(|app, _, cx| {
        app.chat_prefs.ghost.enabled = true;
        app.open_settings(None, cx);
        app.show_settings_sub(super::settings_window::SubPage::Qiro, cx);
    }),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-privacy").setup(|app, _, cx| {
        app.chat_prefs.ghost.enabled = true;
        app.open_settings(None, cx);
        app.show_settings_sub(super::settings_window::SubPage::ExtrasPrivacy, cx);
    }),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-chats").setup(|app, _, cx| {
        app.open_settings(None, cx);
        app.show_settings_sub(super::settings_window::SubPage::ExtrasChats, cx);
    }),
    // The history with every Chats switch on: seconds, «изм.», spoilers open.
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-extras-chats-on",
        "screenshot demo — Qiro Chats switches on"
    )
    .setup(|app, _, cx| {
        app.set_chat_prefs(cx, |c| {
            c.chats = qiro::extras::ChatsPrefs {
                show_seconds: true,
                short_edited: true,
                reveal_spoilers: true,
                hide_sponsored: true,
            }
        });
    }),
];
