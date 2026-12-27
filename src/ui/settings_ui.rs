//! settings sections: archive, contacts, calls, media/auto-download.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::privacy::PrivacyEditorTarget;
use super::settings_state::SettingsBox;
use super::settings_window::rows::{card, card_note, section_heading, switch_row, titled_card};
use super::shell::{DialogKind, QiroShell};
use crate::ui::settings_window::rows::{ROW_CAPTION_SIZE, ROW_TITLE_SIZE};
use crate::ui::{status_note::StatusNote, user_error::user_error_for};
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::switch_row::SwitchRowExt as _;
use gpui_kit::component::table::TableCell;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use qiro::data_settings::NetworkKind;
use qiro::lang::{keys, tr};
use qiro::privacy::PrivacyKeyState;
use qiro::settings::CallPrefs;
use qiro::telegram::requests::{ArchiveChatListSettings, PrivacyWho};
use qiro::telegram::requests_privacy::PrivacySettingKey;
use std::cell::Cell;
use std::rc::Rc;
/// Slice CL2: the three `archiveChatListSettings` fields (schema
/// 1.8.67, line 3512) as (section title, toggle label, description),
/// in schema order. Labels mirror TGX
/// `SettingsArchiveChatListController`.
pub(super) const ARCHIVE_SETTING_ROWS: [(qiro::lang::Key, qiro::lang::Key, qiro::lang::Key); 3] = [
    (
        keys::Q_PREFS_CHATS_FROM_UNKNOWN_USERS,
        keys::SETTINGS_AUTO_ARCHIVE,
        keys::SETTINGS_AUTO_ARCHIVE_ABOUT,
    ),
    (
        keys::SETTINGS_UNMUTED_CHATS,
        keys::SETTINGS_ALWAYS_IN_ARCHIVE,
        keys::SETTINGS_UNMUTED_CHATS_ABOUT,
    ),
    (
        keys::SETTINGS_CHATS_FROM_FOLDERS,
        keys::SETTINGS_ALWAYS_IN_ARCHIVE,
        keys::SETTINGS_CHATS_FROM_FOLDERS_ABOUT,
    ),
];

/// One archive setting as tdesktop lays it out: its heading, the switch in
/// a card, and what it does under it.
fn archive_setting_block(title: &str, row: AnyElement, about: &str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_heading(title, cx))
        .child(card(cx).p_1().child(row))
        .child(card_note(about, cx))
}

/// Slice CL2: read one `archiveChatListSettings` field by schema-order
/// index.
pub(super) fn archive_setting_get(settings: &ArchiveChatListSettings, index: usize) -> bool {
    match index {
        0 => settings.archive_and_mute_new_chats_from_unknown_users,
        1 => settings.keep_unmuted_chats_archived,
        2 => settings.keep_chats_from_folders_archived,
        _ => false,
    }
}

/// Slice CL2: write one `archiveChatListSettings` field by schema-order
/// index.
pub(super) fn archive_setting_set(
    settings: &mut ArchiveChatListSettings,
    index: usize,
    value: bool,
) {
    match index {
        0 => settings.archive_and_mute_new_chats_from_unknown_users = value,
        1 => settings.keep_unmuted_chats_archived = value,
        2 => settings.keep_chats_from_folders_archived = value,
        _ => {}
    }
}

impl QiroApp {
    /// Slice CL2: open the archive auto-settings dialog (TGX
    /// `SettingsArchiveChatListController` fetches
    /// `getArchiveChatListSettings` on open).
    pub(super) fn open_archive_settings(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut()
            && let Err(err) = live.driver.fetch_archive_chat_list_settings()
        {
            self.set_note(StatusNote::error(user_error_for(
                keys::Q_NOTES_FAILED_ARCHIVE_SETTINGS,
                &err,
            )));
        }
        self.settings.set_box(SettingsBox::ArchiveSettings, true);
        self.open_box(DialogKind::ArchiveSettings);
        cx.notify();
    }

    /// Slice CL2: flip one archive auto-setting — optimistic local flip
    /// plus `setArchiveChatListSettings`; a refusal restores the old
    /// values (driver rollback).
    /// kit Phase 6: write the requested value (was: flip the bit).
    pub(super) fn set_archive_setting(&mut self, index: usize, on: bool, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            let Some(mut settings) = live.driver.session.chat_list.archive_chat_list_settings()
            else {
                self.set_note(StatusNote::silent(tr(
                    keys::Q_PREFS_ARCHIVE_SETTINGS_STILL_LOADING,
                )));
                cx.notify();
                return;
            };
            archive_setting_set(&mut settings, index, on);
            if let Err(err) = live.driver.set_archive_chat_list_settings(settings) {
                self.set_note(StatusNote::error(user_error_for(
                    keys::Q_NOTES_FAILED_ARCHIVE_SETTINGS,
                    &err,
                )));
            }
        } else if let Some(session) = self.demo_session.as_mut()
            && let Some(mut settings) = session.chat_list.archive_chat_list_settings()
        {
            archive_setting_set(&mut settings, index, on);
            // box-host: a setting of the open archive box; it does not ask for the suggestion box
            session.chat_list.edit_archive_settings(Some(settings));
        }
        cx.notify();
    }

    /// kit Phase 2 (redo): storage usage hosted in a kit `Dialog` via
    /// `window.open_dialog`. Esc / backdrop / ✕ clear state via `on_close`.
    /// Phase 6: put arbitrary content in a static kit [`TableCell`]. The
    /// cell's inherent `.child()` only accepts kit table parts (it shadows
    /// [`ParentElement::child`]), so content goes through the trait method.
    pub(crate) fn table_cell(content: impl IntoElement) -> TableCell {
        ParentElement::child(TableCell::new(), content)
    }

    /// kit Phase 2 (redo): archive settings hosted in a kit `Dialog`
    /// via `window.open_dialog`. Title/footer go to the kit slots;
    /// Esc / backdrop / ✕ clear the session flag through `on_close`.
    pub(super) fn build_archive_settings_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::ArchiveSettings, |this, _, _| {
                this.set_archive_settings_open(false)
            });
        app.update(cx, |this, cx| {
            let settings = this
                .session()
                .and_then(|s| s.chat_list.archive_chat_list_settings());
            let loading = this
                .session()
                .is_some_and(|s| s.chat_list.archive_settings_loading());
            let mut body = div().flex().flex_col().gap_3();
            if loading {
                body = body.children(super::gift_send_ui::waiting_rows(3));
            } else if settings.is_none() {
                body = body
                    .child(
                        div()
                            .text_size(ROW_CAPTION_SIZE)
                            .text_color(cx.theme().muted_foreground)
                            .child(tr(keys::Q_PREFS_COULD_NOT_LOAD_ARCHIVE_SETTINGS)),
                    )
                    .child(
                        Button::new("archive-settings-retry")
                            .label(tr(keys::BOT_DOWNLOAD_RETRY))
                            .secondary()
                            .small()
                            .rounded_full()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_archive_settings(cx);
                                this.close_kit_dialog_if_done(
                                    DialogKind::ArchiveSettings,
                                    window,
                                    cx,
                                );
                            })),
                    );
            } else if let Some(settings) = settings {
                let mute_offered = this.archive_mute_offered(&settings);
                for (index, (title, label, desc)) in ARCHIVE_SETTING_ROWS.iter().enumerate() {
                    if index == 0 && !mute_offered {
                        continue;
                    }
                    let enabled = archive_setting_get(&settings, index);
                    body = body.child(archive_setting_block(
                        tr(*title),
                        switch_row(
                            format!("archive-setting-{index}"),
                            tr(*label),
                            None,
                            enabled,
                            cx.listener(move |this, &on: &bool, window, cx| {
                                this.set_archive_setting(index, on, cx);
                                this.close_kit_dialog_if_done(
                                    DialogKind::ArchiveSettings,
                                    window,
                                    cx,
                                );
                            }),
                            cx,
                        ),
                        tr(*desc),
                        cx,
                    ));
                }
            }
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(tr(
                    keys::SETTINGS_ARCHIVE_TITLE,
                )))
                .content(crate::ui::shell::scrollable_dialog_content({
                    // `content` needs an `Fn` closure, but the body is built once
                    // per dialog render — hand it over through a one-shot cell.
                    let body = Rc::new(Cell::new(Some(body.into_any_element())));
                    move |content, _, _| {
                        let body = body.take().unwrap_or_else(|| div().into_any_element());
                        content.child(body)
                    }
                }))
                .on_close(on_close)
        })
    }

    /// Slice CL2: show/hide the archive settings dialog on the active
    /// session.
    pub(super) fn set_archive_settings_open(&mut self, open: bool) {
        self.settings.set_box(SettingsBox::ArchiveSettings, open);
    }

    /// Phase C2i: call settings — confirm-before-calling (real +
    /// persisted), who-can-call-me and P2P (real TDLib privacy), and
    /// the honest "saved, not yet applied" less-data toggle.
    /// Phase 6: call prefs are kit `Switch`es, privacy who-groups are
    /// kit `RadioGroup`s (was: hand-rolled ●/○ rows). Behavior unchanged.
    pub(super) fn call_settings_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = self
            .session()
            .map(|session| session.calls.prefs.clone())
            .unwrap_or_default();
        // The same rules as Privacy and security > Who can call me, with
        // their exceptions: a choice made here keeps the exception lists.
        let rule_state = |key: PrivacySettingKey| {
            self.session()
                .and_then(|session| session.settings.privacy.get(&key).cloned())
        };
        let who_of =
            |key: PrivacySettingKey| rule_state(key).and_then(|s| s.detail().and_then(|d| d.who));
        let allow_calls = who_of(PrivacySettingKey::AllowCalls);
        let p2p = who_of(PrivacySettingKey::PeerToPeer);
        let privacy_loading = [PrivacySettingKey::AllowCalls, PrivacySettingKey::PeerToPeer]
            .into_iter()
            .any(|key| {
                matches!(
                    rule_state(key),
                    None | Some(PrivacyKeyState::Loading { .. })
                )
            });
        let failed = |key: PrivacySettingKey| {
            matches!(rule_state(key), Some(PrivacyKeyState::Failed { .. }))
        };
        let allow_failed = failed(PrivacySettingKey::AllowCalls).then(|| {
            self.call_privacy_failed("call-privacy-allow", PrivacySettingKey::AllowCalls, cx)
        });
        let p2p_failed = failed(PrivacySettingKey::PeerToPeer).then(|| {
            self.call_privacy_failed("call-privacy-p2p", PrivacySettingKey::PeerToPeer, cx)
        });
        let ptt_section = self.push_to_talk_settings(&prefs.push_to_talk, cx);
        let mic_test_section = self.mic_test_section(cx);
        let device_prefs_section = self.call_device_prefs_section(cx);
        let mic_test_section = self.setting_stand_in(
            device_prefs_section.is_none(),
            &["calls.accept_on_device", "calls.system_sound_prefs"],
            mic_test_section,
            cx,
        );
        let mic_test_section = self.setting_spot(&["calls.mic_test"], mic_test_section, cx);
        // Phase 6: one kit RadioGroup per privacy setting. Controlled:
        // the chosen index writes the value and the owner re-renders.
        let privacy_group =
            |id: &'static str, current: Option<PrivacyWho>, key: PrivacySettingKey| {
                const WHOS: [PrivacyWho; 3] = [
                    PrivacyWho::Everybody,
                    PrivacyWho::Contacts,
                    PrivacyWho::Nobody,
                ];
                const LABELS: [qiro::lang::Key; 3] = [
                    keys::EDIT_PRIVACY_EVERYONE,
                    keys::Q_PREFS_MY_CONTACTS,
                    keys::Q_PREFS_NOBODY,
                ];
                let selected = current.and_then(|w| WHOS.iter().position(|x| *x == w));
                RadioGroup::vertical(id)
                    .selected_index(selected)
                    .children(
                        WHOS.iter().zip(LABELS.iter()).map(|(who, label)| {
                            Radio::new(format!("{id}-{who:?}")).label(tr(*label))
                        }),
                    )
                    .on_click(cx.listener(move |this, &ix, window, cx| {
                        if let Some(&who) = WHOS.get(ix) {
                            this.set_privacy_target_who(
                                PrivacyEditorTarget::Rule(key),
                                who,
                                window,
                                cx,
                            );
                        }
                    }))
            };
        // Phase 6: a kit Switch row with the title/caption beside it
        // (was: a clickable row with a ●/○ bullet).
        let pref_row = |id: &'static str,
                        on: bool,
                        title: &'static str,
                        caption: &'static str,
                        set: fn(&mut CallPrefs, bool)| {
            // Text first and wrapping, the switch at the end (iOS).
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py(px(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().text_size(ROW_TITLE_SIZE).child(title))
                        .child(
                            div()
                                .text_size(ROW_CAPTION_SIZE)
                                .text_color(cx.theme().muted_foreground)
                                .child(caption),
                        ),
                )
                .child(
                    div().flex_none().child(
                        Switch::new(format!("{id}-switch"))
                            .checked(on)
                            .accessibility_label(title)
                            .on_click(cx.listener(move |this, &on, _, cx| {
                                this.set_call_pref(|prefs| set(prefs, on), cx);
                            })),
                    ),
                )
                .switch_row()
        };
        // Qiro: each heading sits above its own card.
        // Text on the shared rows' 22 from the card edge (8 + the rows' 8 + 4
        // card pad), switches 22 from the right, like every other page.
        let settings_rows = div()
            .flex()
            .flex_col()
            .pl(px(18.))
            .pr(px(14.))
            .py(px(8.))
            .child(self.setting_spot(
                &["calls.confirm_before_calling"],
                pref_row(
                    "call-pref-confirm",
                    prefs.confirm_before_calling,
                    tr(keys::Q_PREFS_CONFIRM_BEFORE_CALLING),
                    tr(keys::Q_PREFS_ASK_BEFORE_PLACING_A_CALL),
                    |prefs, on| prefs.confirm_before_calling = on,
                ),
                cx,
            ))
            // Slice calls-proxy: "Use proxy for calls" (official:
            // Settings → Data & Storage → Proxy). Client-side toggle in
            // CallPrefs — the TDLib schema has no such option; when on,
            // the client routes call media through the enabled proxy
            // (SOCKS5 only, see `calls::proxy::proxy_for_calls`).
            .child(pref_row(
                "call-pref-proxy",
                prefs.use_proxy_for_calls,
                tr(keys::PROXY_USE_FOR_CALLS),
                tr(keys::Q_PREFS_ROUTE_CALLS_THROUGH_THE_ENABLED),
                |prefs, on| prefs.use_proxy_for_calls = on,
            ))
            .child({
                // Slice S4: "Use less data for calls" is a real TDLib
                // setting (`autoDownloadSettings.use_less_data_for_calls`,
                // schema 1.8.67 :9856) — one toggle driving all three
                // networks — replacing the old local-only CallPrefs flag.
                let on = self.session().is_some_and(|s| {
                    s.settings.data_storage.seeded.is_seeded()
                        && NetworkKind::ALL.iter().all(|n| {
                            s.settings
                                .data_storage
                                .for_network(*n)
                                .use_less_data_for_calls
                        })
                });
                let row = div()
                    .id("call-pref-less-data")
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .py(px(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(ROW_TITLE_SIZE)
                                    .child(tr(keys::Q_PREFS_USE_LESS_DATA_FOR_CALLS)),
                            )
                            .child(
                                div()
                                    .text_size(ROW_CAPTION_SIZE)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(tr(keys::Q_PREFS_LOWER_DATA_USAGE_DURING_TELEGRAM)),
                            ),
                    )
                    .child(
                        div().flex_none().child(
                            Switch::new("call-pref-less-data-switch")
                                .checked(on)
                                .accessibility_label(tr(keys::Q_PREFS_USE_LESS_DATA_FOR_CALLS))
                                .on_click(cx.listener(move |this, &on, _, cx| {
                                    if let Some(live) = this.live.as_mut() {
                                        if live.driver.set_less_data_for_calls(on).is_err() {
                                            this.set_note(StatusNote::error(tr(
                                                keys::Q_PREFS_COULDNT_UPDATE_CALL_SETTINGS,
                                            )));
                                        }
                                    } else if let Some(demo) = this.demo_session.as_mut() {
                                        // Demo: show the chosen value immediately
                                        // (no live TDLib to confirm it).
                                        for n in NetworkKind::ALL {
                                            demo.settings
                                                .data_storage
                                                .for_network_mut(n)
                                                .use_less_data_for_calls = on;
                                        }
                                        demo.settings.data_storage.seeded =
                                            qiro::data_settings::PresetsSeed::Seeded;
                                    }
                                    cx.notify();
                                })),
                        ),
                    )
                    .switch_row();
                self.setting_spot(&["calls.less_data"], row, cx)
            })
            .child(ptt_section)
            .child(mic_test_section)
            .children(device_prefs_section);
        let allow_card = if let Some(row) = allow_failed {
            row
        } else if privacy_loading && allow_calls.is_none() {
            v_flex()
                .gap_2()
                .children(crate::ui::gift_send_ui::waiting_rows(2))
                .into_any_element()
        } else {
            privacy_group(
                "call-privacy-allow",
                allow_calls,
                PrivacySettingKey::AllowCalls,
            )
            .into_any_element()
        };
        let p2p_card = if let Some(row) = p2p_failed {
            row
        } else if privacy_loading && p2p.is_none() {
            v_flex()
                .gap_2()
                .children(crate::ui::gift_send_ui::waiting_rows(2))
                .into_any_element()
        } else {
            privacy_group("call-privacy-p2p", p2p, PrivacySettingKey::PeerToPeer).into_any_element()
        };
        let inset = |el: AnyElement| {
            vec![
                div()
                    .pl(px(26.))
                    .pr(px(22.))
                    .py(px(12.))
                    .child(el)
                    .into_any_element(),
            ]
        };
        div()
            .flex()
            .flex_col()
            .gap(px(super::settings_window::rows::CARD_GAP))
            .child(titled_card(
                tr(keys::SETTINGS_SECTION_CALL_SETTINGS),
                vec![settings_rows.into_any_element()],
                cx,
            ))
            .child(titled_card(
                tr(keys::EDIT_PRIVACY_CALLS_HEADER),
                inset(allow_card),
                cx,
            ))
            .child(titled_card(
                tr(keys::Q_PREFS_PEER_TO_PEER_CALLS),
                inset(p2p_card),
                cx,
            ))
    }

    /// One Calls privacy rule that did not load: its own line and a Retry
    /// that asks for that rule again.
    fn call_privacy_failed(
        &self,
        id: &'static str,
        key: PrivacySettingKey,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .px_2()
            .child(
                div()
                    .text_size(ROW_CAPTION_SIZE)
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_PREFS_COULDN_T_LOAD_PRIVACY_SETTINGS)),
            )
            .child(
                div().debug_selector(|| format!("{id}-retry")).child(
                    Button::new(format!("{id}-retry"))
                        .label(tr(keys::BOT_DOWNLOAD_RETRY))
                        .secondary()
                        .small()
                        .rounded_full()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(live) = this.live.as_mut() {
                                let _ = live.driver.fetch_privacy_rules(key);
                            }
                            cx.notify();
                        })),
                ),
            )
            .into_any_element()
    }

    /// Settings → Chats, media and messages: one card per subject under
    /// its own heading (Qiro `settings_chat.cpp`), not one long card.
    /// MED2 HQ round videos, MED4 Instant View, double-click, the quick
    /// reaction, autoplay and the message buttons.
    pub(super) fn media_settings_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use super::settings_window::rows::{CARD_GAP, group};
        let prefs = self.session().map(|session| &session.settings.media_prefs);
        let hq = prefs.is_some_and(|prefs| prefs.hq_round_videos);
        let iv_mode = prefs
            .map(|prefs| prefs.instant_view_mode)
            .unwrap_or(qiro::settings::InstantViewMode::Telegram);
        let iv_modes = [
            (
                tr(keys::SETTINGS_TTL_AFTER_OFF),
                qiro::settings::InstantViewMode::Off,
            ),
            (
                tr(keys::Q_PREFS_TELEGRAM_LINKS),
                qiro::settings::InstantViewMode::Telegram,
            ),
            (
                tr(keys::Q_PREFS_ALL_LINKS),
                qiro::settings::InstantViewMode::All,
            ),
        ];
        let iv_selected = iv_modes.iter().position(|(_, mode)| *mode == iv_mode);
        // A block that draws its own muted title and 8 inset: in a card of
        // its own, its text lands on the rows' 22.
        let _block = |el: AnyElement| {
            group(
                None,
                [div().px(px(14.)).py(px(6.)).child(el).into_any_element()],
            )
            .into_any_element()
        };
        let media = group(
            Some(tr(keys::Q_PREFS_MEDIA_SETTINGS)),
            [
                self.setting_spot(
                    &["chats.hq_round_videos"],
                    switch_row(
                        "media-pref-hq-round-switch",
                        tr(keys::Q_PREFS_RECORD_HQ_ROUND_VIDEOS),
                        Some(tr(keys::Q_PREFS_CAPTURE_ROUND_VIDEO_NOTES_AT)),
                        hq,
                        cx.listener(|this, &on, _, cx| this.set_hq_round_videos(on, cx)),
                        cx,
                    ),
                    cx,
                ),
                self.setting_spot(
                    &["chats.loop_stickers"],
                    switch_row(
                        "media-pref-loop-stickers",
                        tr(keys::SETTINGS_LOOP_STICKERS),
                        None,
                        prefs.is_none_or(|prefs| prefs.loop_animated_stickers),
                        cx.listener(|this, &on, _, cx| {
                            this.stop_sticker_playback();
                            this.set_media_pref(|prefs| prefs.loop_animated_stickers = on, cx);
                        }),
                        cx,
                    ),
                    cx,
                ),
            ],
        );
        let on_device = prefs.is_none_or(|prefs| prefs.device_speech);
        let mut speech_rows = vec![self.setting_spot(
            &["chats.device_speech"],
            switch_row(
                "media-pref-device-speech",
                tr(keys::Q_PREFS_SPEECH_DEVICE),
                Some(tr(keys::Q_PREFS_SPEECH_DEVICE_ABOUT)),
                on_device,
                cx.listener(|this, &on, _, cx| {
                    this.set_media_pref(|prefs| prefs.device_speech = on, cx);
                }),
                cx,
            ),
            cx,
        )];
        speech_rows.push(self.setting_spot(
            &["chats.device_speech_new"],
            switch_row(
                "media-pref-device-speech-new",
                tr(keys::Q_PREFS_SPEECH_NEW),
                None,
                on_device && prefs.is_none_or(|prefs| prefs.device_speech_new),
                cx.listener(move |this, &on, _, cx| {
                    if on_device {
                        this.set_media_pref(|prefs| prefs.device_speech_new = on, cx);
                    }
                }),
                cx,
            ),
            cx,
        ));
        let speech = group(Some(tr(keys::Q_PREFS_SPEECH)), speech_rows);
        let autoplay = group(
            Some(tr(keys::MEDIA_AUTO_PLAY)),
            [
                self.setting_spot(
                    &["chats.autoplay_gifs"],
                    switch_row(
                        "media-pref-autoplay-gifs",
                        tr(keys::Q_PREFS_AUTOPLAY_GIFS),
                        None,
                        prefs.is_none_or(|prefs| prefs.autoplay_gifs),
                        cx.listener(|this, &on, _, cx| {
                            this.set_media_pref(|prefs| prefs.autoplay_gifs = on, cx);
                            if !on {
                                this.stop_animation_playback();
                                this.players.inline_videos.clear();
                            }
                            cx.notify();
                        }),
                        cx,
                    ),
                    cx,
                ),
                self.setting_spot(
                    &["chats.autoplay_videos"],
                    switch_row(
                        "media-pref-autoplay-videos",
                        tr(keys::Q_PREFS_AUTOPLAY_VIDEOS),
                        None,
                        prefs.is_none_or(|prefs| prefs.autoplay_videos),
                        cx.listener(|this, &on, _, cx| {
                            this.set_media_pref(|prefs| prefs.autoplay_videos = on, cx);
                            if !on {
                                this.players.inline_videos.clear();
                            }
                            cx.notify();
                        }),
                        cx,
                    ),
                    cx,
                ),
            ],
        );
        let instant_view = group(
            Some(tr(keys::Q_PREFS_INSTANT_VIEW)),
            [self.setting_spot(
                &["chats.instant_view"],
                div()
                    .id("media-pref-instant-view")
                    .pl(px(22.))
                    .pr(px(18.))
                    .py(px(8.))
                    .child(
                        RadioGroup::vertical("media-pref-instant-view-group")
                            .selected_index(iv_selected)
                            .children(iv_modes.iter().map(|(label, _)| {
                                Radio::new(format!("instant-view-{label}")).label(*label)
                            }))
                            .on_click(cx.listener(move |this, &ix: &usize, _, cx| {
                                if let Some(mode) = iv_modes.get(ix).map(|entry| entry.1) {
                                    this.set_media_pref(|prefs| prefs.instant_view_mode = mode, cx);
                                }
                            })),
                    ),
                cx,
            )],
        );
        let messages = group(
            Some(tr(keys::Q_PREFS_MESSAGES)),
            [
                self.corner_button_switches(cx),
                self.setting_spot(&["chats.swipe_next_channel"], self.pull_next_switch(cx), cx),
            ],
        );
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(media)
            .child(speech)
            .child(autoplay)
            .child(instant_view)
            // Qiro: every section's heading sits over its card.
            .child(group(
                Some(tr(keys::Q_LEFTOVERS_DOUBLE_CLICK_A_MESSAGE_TO)),
                [self.setting_spot(&["chats.double_click"], self.quick_action_radios(cx), cx)],
            ))
            .child(group(
                Some(tr(keys::SETTINGS_CHAT_REACTIONS_TITLE)),
                [self.setting_spot(
                    &["chats.quick_reaction"],
                    self.quick_reaction_picker(cx),
                    cx,
                )],
            ))
            .child(messages)
    }
}

impl QiroApp {
    /// Whether the archive-and-mute switch is offered (tdesktop
    /// `SetupArchiveAndMute`): the server allows it, it is on, or Premium.
    fn archive_mute_offered(&self, settings: &ArchiveChatListSettings) -> bool {
        self.session().is_some_and(|s| {
            s.chat_list
                .archive_mute
                .switch_shown(settings, s.is_premium())
        })
    }

    /// Privacy and security > Archive and Mute (tdesktop
    /// `settings_privacy_security.cpp`): the three archive switches,
    /// including the one for chats from folders, inline.
    pub(crate) fn archive_privacy_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session();
        let settings = session.and_then(|s| s.chat_list.archive_chat_list_settings());
        let loading = session.is_some_and(|s| s.chat_list.archive_settings_loading());
        let mut section = div().flex().flex_col().gap_3();
        let Some(settings) = settings else {
            return section
                .child(
                    self.setting_spot(
                        &[
                            "privacy.archive_unknown",
                            "privacy.archive_unmuted",
                            "privacy.archive_folders",
                        ],
                        div()
                            .id("archive-privacy-note")
                            .px_2()
                            .text_size(ROW_CAPTION_SIZE)
                            .text_color(cx.theme().muted_foreground)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .map(|note| {
                                if loading {
                                    note.children(super::gift_send_ui::waiting_rows(3))
                                } else {
                                    note.child(tr(keys::Q_PREFS_COULDNT_LOAD_THESE_SETTINGS))
                                }
                            }),
                        cx,
                    ),
                )
                .into_any_element();
        };
        let mute_offered = self.archive_mute_offered(&settings);
        for (index, (title, label, desc)) in ARCHIVE_SETTING_ROWS.iter().enumerate() {
            if index == 0 && !mute_offered {
                continue;
            }
            let ids: &'static [&'static str] = match index {
                0 => &["privacy.archive_unknown"],
                1 if !mute_offered => &["privacy.archive_unmuted", "privacy.archive_unknown"],
                1 => &["privacy.archive_unmuted"],
                _ => &["privacy.archive_folders"],
            };
            section = section.child(self.setting_spot(
                ids,
                archive_setting_block(
                    tr(*title),
                    switch_row(
                        format!("archive-privacy-{index}"),
                        tr(*label),
                        None,
                        archive_setting_get(&settings, index),
                        cx.listener(move |this, &on: &bool, _, cx| {
                            this.set_archive_setting(index, on, cx);
                        }),
                        cx,
                    ),
                    tr(*desc),
                    cx,
                ),
                cx,
            ));
        }
        section.into_any_element()
    }
}

crate::ui::shell::register_dialogs! {
    ArchiveSettings => DialogSpec::new(
        500,
        |app| app.settings.box_open(SettingsBox::ArchiveSettings),
        QiroApp::build_archive_settings_dialog,
    )
    .close(|app, _, _| app.set_archive_settings_open(false)),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "calls_privacy_tests.rs"]
mod calls_privacy_tests;
