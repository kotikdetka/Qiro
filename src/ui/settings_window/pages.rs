//! What each settings page shows. Pages whose controls still live in their
//! own boxes list rows that open those boxes over the settings window, so
//! closing one comes back here.
#![deny(clippy::indexing_slicing)]

use super::rows::{CARD_GAP, ROW_TEXT_X, card, card_note, group, link_row, link_row_tinted};
use super::{QiroApp, SubPage};
use crate::ui::navigation::NavigationAction as Nav;
use gpui_kit::assets::IconName;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::settings_catalog::Page;

/// Older settings sections, each with its own heading: one card per
/// section, as Qiro puts one meaning in one card.
/// No surface when there is nothing to show (no tray, say).
pub(in crate::ui) fn cards(sections: impl IntoIterator<Item = AnyElement>) -> Option<AnyElement> {
    let sections: Vec<AnyElement> = sections.into_iter().collect();
    (!sections.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .children(sections.into_iter().map(|section| {
                group(
                    None,
                    [div()
                        .flex()
                        .flex_col()
                        .pl(px(ROW_TEXT_X))
                        .pr(px(18.))
                        .py(px(8.))
                        .child(section)
                        .into_any_element()],
                )
                .into_any_element()
            }))
            .into_any_element()
    })
}

/// Sections that draw their own heading and card (Qiro), one under
/// another.
pub(super) fn stack(sections: impl IntoIterator<Item = AnyElement>) -> Option<AnyElement> {
    let sections: Vec<AnyElement> = sections.into_iter().collect();
    (!sections.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .children(sections)
            .into_any_element()
    })
}

/// One-row sections of one kind in a single card: each still draws its own
/// row, and they share the card's fill.
fn joined(sections: Vec<AnyElement>, cx: &App) -> Option<AnyElement> {
    (!sections.is_empty()).then(|| card(cx).children(sections).into_any_element())
}

pub(super) fn sub_title(sub: SubPage) -> &'static str {
    tr(match sub {
        SubPage::Experimental => keys::SETTINGS_EXPERIMENTAL,
        SubPage::AskQuestion => keys::SETTINGS_ASK_QUESTION,
        SubPage::Qiro => keys::Q_SETTINGS_QIRO,
        SubPage::ExtrasPrivacy => keys::Q_EXTRAS_PRIVACY,
        SubPage::ExtrasChats => keys::Q_EXTRAS_CHATS,
        SubPage::ExtrasDeleted => keys::Q_EXTRAS_DELETED,
        SubPage::ExtrasCommands => keys::Q_EXTRAS_COMMANDS,
        SubPage::ExtrasStreamer => keys::Q_EXTRAS_STREAMER,
        SubPage::ExtrasCustomize => keys::Q_EXTRAS_CUSTOMIZE,
        SubPage::ExtrasTools => keys::Q_EXTRAS_TOOLS,
    })
}

impl QiroApp {
    /// A row that runs a navigation action (most open a box).
    pub(super) fn nav_row(
        &self,
        action: Nav,
        title: &'static str,
        value: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The tiles of the same rows in the settings list.
        let (icon, tint) = match action {
            Nav::Premium => (Some(IconName::StarFill), Some(0x9a5ef0)),
            Nav::Stars => (Some(IconName::Sparkles), Some(0xf5a623)),
            Nav::MyGifts => (Some(IconName::Gift), Some(0xf2544c)),
            Nav::Business => (Some(IconName::Briefcase), Some(0x34aadc)),
            Nav::Subscriptions => (Some(IconName::Coins), Some(0x3ec762)),
            _ => (None, None),
        };
        link_row_tinted(
            SharedString::from(format!("settings-row-{action:?}")),
            icon,
            tint.map(|tint| rgb(tint).into()),
            title,
            value,
            cx.listener(move |this, _, window, cx| this.navigate(action, window, cx)),
            cx,
        )
    }

    pub(super) fn settings_page_body(&mut self, page: Page, cx: &mut Context<Self>) -> AnyElement {
        let column = div().flex().flex_col().gap(px(CARD_GAP)).w_full();
        match page {
            Page::Account => self.account_page(cx),
            Page::Notifications => column.child(self.notifications_page(cx)),
            Page::Privacy => column.child(self.privacy_page(cx)),
            Page::Devices => column.child(self.sessions_page(cx)),
            Page::Chats => column
                .child(self.media_settings_section(cx))
                .children(stack([
                    self.setting_spot(
                        &["chats.send_key"],
                        self.appearance_send_key_section(cx),
                        cx,
                    ),
                    self.appearance_spellcheck_section(cx),
                    self.appearance_suggest_emoji_section(cx),
                ]))
                .child(group(
                    Some(tr(keys::Q_SETTINGS_CHATS_SEC_EMOJI)),
                    [
                        self.setting_spot(
                            &["chats.emoji_packs"],
                            link_row(
                                "open-emoji-sets",
                                tr(keys::Q_PREFS_EMOJI_SETS),
                                None,
                                cx.listener(|this, _, window, cx| this.open_emoji_sets(window, cx)),
                                cx,
                            ),
                            cx,
                        ),
                        self.setting_spot(
                            &["chats.sticker_suggestions"],
                            self.sticker_suggest_section(cx),
                            cx,
                        ),
                        self.setting_spot(
                            &["chats.archived_stickers"],
                            self.nav_row(
                                Nav::ArchivedStickers,
                                tr(keys::STICKERS_YOU_HAVE),
                                None,
                                cx,
                            ),
                            cx,
                        ),
                    ],
                )),
            Page::Appearance => {
                self.download_wallpaper_files();
                self.sync_glass_tuner(cx);
                if self.preferences.system_accent.is_unread() {
                    self.refresh_system_accent(cx);
                }
                column
                    .children(stack([
                        self.app_themes_section(cx),
                        self.appearance_auto_night_section(cx),
                    ]))
                    // Qiro: a settings row with a chevron, not a wide button.
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(group(
                                Some(tr(keys::Q_MISC_YOUR_COLOR)),
                                [link_row(
                                    "appearance-your-color",
                                    tr(keys::SETTINGS_THEME_NAME_COLOR),
                                    None,
                                    cx.listener(|this, _, _, cx| {
                                        this.open_peer_color_dialog(
                                            qiro::peer_color::PeerColorTab::Name,
                                            cx,
                                        )
                                    }),
                                    cx,
                                )],
                            ))
                            .child(card_note(tr(keys::Q_MISC_NAME_COLOR_PROFILE_COLOR_AND), cx)),
                    )
                    .children(stack([
                        self.appearance_wallpaper_section(cx),
                        self.appearance_telegram_wallpapers_section(cx),
                    ]))
                    .children(stack([
                        self.appearance_scale_section(cx),
                        self.appearance_layout_section(cx),
                        self.appearance_compact_mode_section(cx),
                        self.appearance_glass_section(cx),
                        self.appearance_font_section(cx),
                        self.appearance_font_family_section(cx),
                    ]))
                    .children(stack([
                        self.appearance_bubble_section(cx),
                        self.appearance_chat_list_section(cx),
                    ]))
            }
            Page::Power => column.child(self.appearance_power_section(cx)),
            Page::System => {
                let tray_ready = qiro::tray::tray_available();
                let tray_options = self.tray_options(tray_ready);
                let tray = qiro::tray::tray_setting_switches(
                    tray_ready,
                    self.appearance.work_mode.has_tray(),
                );
                let autostart = self.general_autostart_section(cx);
                let autostart = self.setting_stand_in(
                    !tray_options.tray_icon,
                    &["system.tray_icon"],
                    autostart,
                    cx,
                );
                let autostart = self.setting_stand_in(
                    !tray_options.taskbar_icon,
                    &["system.taskbar_icon"],
                    autostart,
                    cx,
                );
                let autostart = self.setting_stand_in(
                    !tray_options.monochrome_icon,
                    &["system.monochrome_icon"],
                    autostart,
                    cx,
                );
                let autostart = self.setting_stand_in(
                    !tray.start_in_tray,
                    &["system.start_in_tray"],
                    autostart,
                    cx,
                );
                let autostart = self.setting_stand_in(
                    !tray.run_in_background,
                    &["system.when_closed"],
                    autostart,
                    cx,
                );
                let mut system = vec![autostart, self.general_link_handler_section(cx)];
                system.extend(self.general_send_to_section(cx));
                let (window, close) =
                    self.window_behavior_sections(qiro::tray::tray_available(), cx);
                column
                    .children(joined(system, cx))
                    .children(joined(window, cx))
                    .children(close)
                    .children(cards([self.update_settings_section(cx)]))
            }
            Page::Folders => column.child(self.folders_page(cx)),
            Page::DataStorage => column.child(self.data_storage_page(cx)),
            Page::Connection => column.child(self.proxy_settings_body(cx)),
            Page::Calls => {
                self.ensure_ptt_delay_slider(cx);
                // The call list lives here, not in the burger (Qiro
                // reaches it only by link): it leaves Settings for the list.
                // The page's own filled tile, as in the settings list.
                let calls = link_row_tinted(
                    "settings-row-Calls",
                    Some(IconName::Phone),
                    Some(super::sidebar::page_tint(Page::Calls)),
                    tr(keys::MENU_CALLS),
                    None,
                    cx.listener(|this, _, window, cx| {
                        this.close_settings();
                        this.navigate(Nav::Calls, window, cx);
                    }),
                    cx,
                );
                column
                    .child(group(None, [calls]))
                    .child(self.call_settings_section(cx))
            }
            Page::Language => column.child(self.language_page(cx)),
            Page::Shortcuts => column
                .children(stack([self.appearance_keybindings_section(cx)]))
                .child(self.shortcuts_reference(cx)),
            Page::Telegram => column.child(group(None, self.telegram_rows(cx))),
            Page::About => column
                .child(self.about_settings_section(cx))
                .child(self.settings_help_footer(cx)),
            Page::Advanced => column.child(self.advanced_settings_page(cx)),
        }
        .into_any_element()
    }

    pub(super) fn settings_sub_body(&mut self, sub: SubPage, cx: &mut Context<Self>) -> AnyElement {
        match sub {
            SubPage::Experimental => self.experimental_settings_page(cx),
            SubPage::AskQuestion => self.ask_question_page(cx),
            SubPage::Qiro => self.extras_settings_page(cx),
            SubPage::ExtrasPrivacy => self.extras_privacy_page(cx),
            SubPage::ExtrasChats => self.extras_chats_page(cx),
            SubPage::ExtrasDeleted => self.extras_deleted_page(cx),
            SubPage::ExtrasCommands => self.extras_commands_page(cx),
            SubPage::ExtrasStreamer => self.extras_streamer_page(cx),
            SubPage::ExtrasCustomize => self.extras_customize_page(cx),
            SubPage::ExtrasTools => self.extras_tools_page(cx),
        }
    }

    /// Premium, Stars, Money, Grams, gifts, Business and subscriptions.
    fn telegram_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let owner = cx.entity().downgrade();
        let money = self.money_settings_row(
            {
                let owner = owner.clone();
                move |_, cx| {
                    let _ = owner.update(cx, |this, cx| this.open_money(cx));
                }
            },
            cx,
        );
        let grams = self.grams_settings_row(
            move |_, cx| {
                let _ = owner.update(cx, |this, cx| this.open_grams(cx));
            },
            cx,
        );
        let has_money = money.is_some();
        let has_grams = grams.is_some();
        let gift = self.session().is_some_and(|s| s.premium_possible());
        let premium_ids: &'static [&'static str] = if gift {
            &["telegram.premium"]
        } else {
            &["telegram.premium", "telegram.send_gift"]
        };
        let stars_ids: &'static [&'static str] = match (has_money, has_grams) {
            (true, true) => &["telegram.stars"],
            (false, true) => &["telegram.stars", "telegram.money"],
            (true, false) => &["telegram.stars", "telegram.grams"],
            (false, false) => &["telegram.stars", "telegram.money", "telegram.grams"],
        };
        let premium = self.nav_row(Nav::Premium, tr(keys::PREMIUM_SUMMARY_TITLE), None, cx);
        let stars = self.nav_row(Nav::Stars, tr(keys::Q_NAVIGATION_STARS), None, cx);
        let my_gifts = self.nav_row(Nav::MyGifts, tr(keys::Q_MONEY_MY_GIFTS), None, cx);
        let business = self.nav_row(Nav::Business, tr(keys::BUSINESS_TITLE), None, cx);
        let subscriptions = self.nav_row(
            Nav::Subscriptions,
            tr(keys::Q_NAVIGATION_STAR_SUBSCRIPTIONS),
            None,
            cx,
        );
        let mut rows = vec![
            self.setting_spot(premium_ids, premium, cx),
            self.setting_spot(stars_ids, stars, cx),
        ];
        rows.extend(money.map(|row| self.setting_spot(&["telegram.money"], row, cx)));
        rows.extend(grams.map(|row| self.setting_spot(&["telegram.grams"], row, cx)));
        rows.extend([
            self.setting_spot(&["telegram.my_gifts"], my_gifts, cx),
            self.setting_spot(&["telegram.business"], business, cx),
        ]);
        // tdesktop's "Premium Gifting", where Premium can be bought.
        if gift {
            let row = link_row_tinted(
                "settings-row-SendGift",
                Some(IconName::Gift),
                Some(rgb(0x2ec4b6).into()),
                tr(keys::SETTINGS_GIFT_PREMIUM),
                None,
                cx.listener(|this, _, window, cx| this.open_gift_recipients(window, cx)),
                cx,
            );
            rows.push(self.setting_spot(&["telegram.send_gift"], row, cx));
        }
        rows.push(self.setting_spot(&["telegram.star_subscriptions"], subscriptions, cx));
        rows
    }
}
