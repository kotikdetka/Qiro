//! Qiro-only pages (`docs/qiro-parity.md`, package E). The rules
//! live in `qiro::extras`; this draws them and drives Private mode.
#![deny(clippy::indexing_slicing)]

mod commands_page;
pub(in crate::ui) mod customize;
mod deleted_page;
mod deleted_page_demo;
pub(in crate::ui) mod feed;
mod feed_demo;
mod ghost_page;
pub(in crate::ui) mod kept_box;
pub(in crate::ui) mod link_box;
pub(in crate::ui) mod link_send;
mod streamer_page;
mod tools_page;
pub(in crate::ui) use tools_page::DcPing;
pub(in crate::ui) mod message_info;
pub(in crate::ui) mod pages;
pub(in crate::ui) mod what_changed;

use super::QiroApp;
use super::settings_window::rows::{
    card_note, group, group_with_reset, link_row_tinted, switch_row_icon, switch_row_with_default,
};
use gpui_kit::assets::IconName;
use gpui_kit::*;
use qiro::extras::{LOCK_ROWS, LockAction, RuleState};
use qiro::lang::{keys, tr};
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
/// `current` with every field `sets` reaches back at its value in
/// `defaults`, or `None` when they all are already (no «Сбросить»).
fn reset_fields<T: Clone + PartialEq>(
    current: &T,
    defaults: &T,
    sets: &[fn(&mut T, bool)],
) -> Option<T> {
    let mut out = current.clone();
    for set in sets {
        let mut on = defaults.clone();
        set(&mut on, true);
        set(&mut out, on == *defaults);
    }
    (out != *current).then_some(out)
}

/// A switch over `ChatPrefs`, as the Streamer, Commands and Deleted pages hold them.
type PrefSet = fn(&mut qiro::settings::ChatPrefs, bool);

/// What a switch shows by default: the value `set` leaves the defaults as they are with.
fn default_of(set: PrefSet) -> bool {
    let defaults = qiro::settings::ChatPrefs::default();
    let mut on = defaults.clone();
    set(&mut on, true);
    on == defaults
}

impl QiroApp {
    /// A `ChatPrefs` switch row with its ↺ arrow back to the default.
    fn pref_switch(
        &self,
        id: &'static str,
        title: qiro::lang::Key,
        about: Option<qiro::lang::Key>,
        value: bool,
        set: PrefSet,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        switch_row_with_default(
            id,
            tr(title),
            about.map(tr),
            value,
            Some(default_of(set)),
            cx.listener(move |this, &on, _, cx| this.set_chat_prefs(cx, |c| set(c, on))),
            cx,
        )
    }

    /// A card of `ChatPrefs` switches with «Сбросить», shown while any of
    /// them is off its default; it puts back only those fields.
    fn pref_group(
        &self,
        id: &'static str,
        title: qiro::lang::Key,
        rows: Vec<AnyElement>,
        sets: &'static [PrefSet],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let moved = sets.iter().any(|set| {
            let mut back = self.chat_prefs.clone();
            set(&mut back, default_of(*set));
            back != self.chat_prefs
        });
        let reset = moved.then(|| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.set_chat_prefs(cx, |c| sets.iter().for_each(|set| set(c, default_of(*set))))
            })
        });
        group_with_reset(id, tr(title), rows, reset, cx).into_any_element()
    }
}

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
        self.session()?.my_user_id.map(|id| id.to_string())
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
        use super::settings_window::SubPage;
        use qiro::settings_catalog::Page;
        // mokaGram's order (`settings_main.cpp` `MokagramSettings`) and
        // tile colours measured on its hub; Streamer is Qiro's own, last.
        let sections = vec![
            section(
                "extras-plugins",
                IconName::LayoutDashboard,
                0xFF9F0A,
                tr(keys::Q_EXTRAS_PLUGINS),
                |this, _, cx| this.open_extras_page(pages::ExtrasPage::Plugins, cx),
            ),
            section(
                "extras-customize",
                IconName::Palette,
                0x34C759,
                tr(keys::Q_EXTRAS_CUSTOMIZE),
                |this, _, cx| this.show_settings_sub(SubPage::ExtrasCustomize, cx),
            ),
            section(
                "extras-privacy",
                IconName::Lock,
                0x8E8E93,
                tr(keys::Q_EXTRAS_PRIVACY),
                |this, _, cx| this.show_settings_sub(SubPage::ExtrasPrivacy, cx),
            ),
            section(
                "extras-security",
                IconName::Shield,
                0x32ADE6,
                tr(keys::Q_EXTRAS_SECURITY),
                |this, _, cx| this.show_settings_page(Page::Privacy, cx),
            ),
            section(
                "extras-deleted",
                IconName::Trash,
                0xFF3B30,
                tr(keys::Q_EXTRAS_DELETED),
                |this, _, cx| this.show_settings_sub(SubPage::ExtrasDeleted, cx),
            ),
            section(
                "extras-chats",
                IconName::MessageSquare,
                0x34C759,
                tr(keys::Q_EXTRAS_CHATS),
                |this, _, cx| this.show_settings_sub(SubPage::ExtrasChats, cx),
            ),
            section(
                "extras-music",
                IconName::Music,
                0x5E5CE6,
                tr(keys::Q_MEDIA_SHARED_TAB_MUSIC),
                |this, window, cx| this.open_extras_music(window, cx),
            ),
            section(
                "extras-performance",
                IconName::Gauge,
                0x5E5CE6,
                tr(keys::SETTINGS_PERFORMANCE),
                |this, _, cx| this.show_settings_page(Page::Power, cx),
            ),
            section(
                "extras-system",
                IconName::Monitor,
                0x5E5CE6,
                tr(keys::Q_EXTRAS_SYSTEM),
                |this, _, cx| this.show_settings_page(Page::System, cx),
            ),
            section(
                "extras-tools",
                IconName::Settings,
                0xA8A9AB,
                tr(keys::Q_EXTRAS_TOOLS),
                |this, _, cx| this.show_settings_sub(SubPage::ExtrasTools, cx),
            ),
            section(
                "extras-commands",
                IconName::MessagesSquare,
                0x34C759,
                tr(keys::Q_EXTRAS_COMMANDS),
                |this, _, cx| this.show_settings_sub(SubPage::ExtrasCommands, cx),
            ),
            section(
                "extras-streamer",
                IconName::EyeOff,
                0xAF52DE,
                tr(keys::Q_EXTRAS_STREAMER),
                |this, _, cx| this.show_settings_sub(SubPage::ExtrasStreamer, cx),
            ),
        ];
        group(None, sections).into_any_element()
    }

    /// "Qiro Settings" → Privacy: Ghost and Private mode, each card with
    /// a note on what it does.
    pub(in crate::ui) fn extras_privacy_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let ghost_cards = self.ghost_cards(cx);
        let locked = self.private_mode_on();
        let mut lock_rows = vec![switch_row_icon(
            "extras-private-mode",
            Some(IconName::Lock),
            tr(keys::Q_EXTRAS_PRIVATE_MODE),
            Some(tr(keys::Q_EXTRAS_PRIVATE_MODE_ABOUT)),
            locked,
            None,
            cx.listener(|this, &on, _, cx| this.set_private_mode(on, cx)),
            cx,
        )];
        lock_rows.extend(LOCK_ROWS.iter().map(|row| {
            let key = row.key;
            switch_row_icon(
                SharedString::from(format!("extras-lock-{}", key.td_type())),
                Some(IconName::LockKeyhole),
                tr(row.title),
                None,
                self.chat_prefs.private_mode.is_picked(row),
                None,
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
            .children(ghost_cards)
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
        let row = |id: &'static str, icon, title, about, value: bool, set: Set| {
            // The default is the value whose setting leaves the defaults as they are.
            let defaults = qiro::extras::ChatsPrefs::default();
            let mut on = defaults;
            set(&mut on, true);
            switch_row_icon(
                id,
                Some(icon),
                tr(title),
                Some(tr(about)),
                value,
                Some(on == defaults),
                cx.listener(move |this, &on, _, cx| {
                    this.set_chat_prefs(cx, |c| set(&mut c.chats, on))
                }),
                cx,
            )
        };
        const MESSAGES: &[Set] = &[
            |c, on| c.short_edited = on,
            |c, on| c.reveal_spoilers = on,
            |c, on| c.select_more = on,
            |c, on| c.hide_blocked = on,
        ];
        let reset_group = |id: &'static str, title, rows: Vec<AnyElement>, sets: &[Set]| {
            let reset =
                reset_fields(&chats, &qiro::extras::ChatsPrefs::default(), sets).map(|to| {
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_chat_prefs(cx, |c| c.chats = to)
                    })
                });
            group_with_reset(id, tr(title), rows, reset, cx)
        };
        let mut messages = vec![
            row(
                "extras-short-edited",
                IconName::Pencil,
                keys::Q_EXTRAS_SHORT_EDITED,
                keys::Q_EXTRAS_SHORT_EDITED_ABOUT,
                chats.short_edited,
                |c, on| c.short_edited = on,
            ),
            row(
                "extras-reveal-spoilers",
                IconName::Eye,
                keys::Q_EXTRAS_REVEAL_SPOILERS,
                keys::Q_EXTRAS_REVEAL_SPOILERS_ABOUT,
                chats.reveal_spoilers,
                |c, on| c.reveal_spoilers = on,
            ),
        ];
        let own_right = switch_row_icon(
            "extras-own-right",
            Some(IconName::PanelRight),
            tr(keys::Q_EXTRAS_OWN_RIGHT),
            Some(tr(keys::Q_EXTRAS_OWN_RIGHT_ABOUT)),
            !self.appearance.messages_left && !self.appearance.adaptive_for_wide,
            Some(!qiro::settings::AppearancePrefs::default().messages_left),
            cx.listener(|this, &on, _, cx| this.set_own_messages_right(on, cx)),
            cx,
        );
        let own_right = self.setting_spot(&["telegram.own_right"], own_right, cx);
        messages.insert(0, own_right);
        let time = vec![row(
            "extras-show-seconds",
            IconName::Clock,
            keys::Q_EXTRAS_SHOW_SECONDS,
            keys::Q_EXTRAS_SHOW_SECONDS_ABOUT,
            chats.show_seconds,
            |c, on| c.show_seconds = on,
        )];
        let ads = row(
            "extras-hide-sponsored",
            IconName::Megaphone,
            keys::Q_EXTRAS_HIDE_SPONSORED,
            keys::Q_EXTRAS_HIDE_SPONSORED_ABOUT,
            chats.hide_sponsored,
            |c, on| c.hide_sponsored = on,
        );
        let ads = vec![self.setting_spot(&["telegram.hide_ads"], ads, cx)];
        let select = row(
            "extras-select-more",
            IconName::ListChecks,
            keys::Q_EXTRAS_SELECT_MORE,
            keys::Q_EXTRAS_SELECT_MORE_ABOUT,
            chats.select_more,
            |c, on| c.select_more = on,
        );
        messages.push(select);
        messages.push(row(
            "extras-hide-blocked",
            IconName::Ban,
            keys::Q_EXTRAS_HIDE_BLOCKED,
            keys::Q_EXTRAS_HIDE_BLOCKED_ABOUT,
            chats.hide_blocked,
            |c, on| c.hide_blocked = on,
        ));
        let profile = vec![row(
            "extras-show-reg-date",
            IconName::CalendarDays,
            keys::Q_EXTRAS_SHOW_REG_DATE,
            keys::Q_EXTRAS_SHOW_REG_DATE_ABOUT,
            chats.show_reg_date,
            |c, on| c.show_reg_date = on,
        )];
        div()
            .flex()
            .flex_col()
            .gap(px(super::settings_window::rows::CARD_GAP))
            .child(reset_group(
                "extras-reset-messages",
                keys::Q_EXTRAS_CHATS_MESSAGES,
                messages,
                MESSAGES,
            ))
            .child(reset_group(
                "extras-reset-time",
                keys::Q_EXTRAS_CHATS_TIME,
                time,
                &[|c, on| c.show_seconds = on],
            ))
            .child(reset_group(
                "extras-reset-ads",
                keys::Q_EXTRAS_CHATS_ADS,
                ads,
                &[|c, on| c.hide_sponsored = on],
            ))
            .child(reset_group(
                "extras-reset-profile",
                keys::Q_EXTRAS_CHATS_PROFILE,
                profile,
                &[|c, on| c.show_reg_date = on],
            ))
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
        app.chat_prefs.ghost.schedule.on = true;
        app.open_settings(None, cx);
        app.show_settings_sub(super::settings_window::SubPage::ExtrasPrivacy, cx);
    }),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-chats").setup(|app, _, cx| {
        app.open_settings(None, cx);
        app.show_settings_sub(super::settings_window::SubPage::ExtrasChats, cx);
    }),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-streamer").setup(|app, _, cx| {
        app.chat_prefs.streamer.enabled = true;
        qiro::streamer::apply(app.chat_prefs.streamer);
        app.open_settings(None, cx);
        app.show_settings_sub(super::settings_window::SubPage::ExtrasStreamer, cx);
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
                show_reg_date: true,
                hide_stories: false,
                select_more: false,
                hide_blocked: false,
            }
        });
    }),
];

#[cfg(test)]
mod reset_tests {
    use super::{default_of, reset_fields};
    use qiro::extras::ChatsPrefs;

    #[test]
    fn a_switch_default_is_read_off_the_default_prefs() {
        let defaults = qiro::settings::ChatPrefs::default();
        assert_eq!(
            default_of(|c, on| c.streamer.enabled = on),
            defaults.streamer.enabled
        );
        assert_eq!(
            default_of(|c, on| c.history.save_deleted = on),
            defaults.history.save_deleted
        );
        assert_eq!(default_of(|c, on| c.inline.math = on), defaults.inline.math);
    }

    #[test]
    fn reset_puts_back_only_its_own_fields_and_is_absent_when_nothing_moved() {
        let defaults = ChatsPrefs::default();
        let sets: &[fn(&mut ChatsPrefs, bool)] =
            &[|c, on| c.short_edited = on, |c, on| c.show_seconds = on];
        assert_eq!(reset_fields(&defaults, &defaults, sets), None);
        let mut moved = defaults;
        moved.short_edited = !defaults.short_edited;
        moved.hide_sponsored = !defaults.hide_sponsored;
        let back = reset_fields(&moved, &defaults, sets);
        let mut want = defaults;
        want.hide_sponsored = moved.hide_sponsored;
        assert_eq!(back, Some(want));
    }
}
