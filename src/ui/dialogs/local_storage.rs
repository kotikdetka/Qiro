//! Batch 6: Data & Storage → local storage (tdesktop
//! `Settings::LocalStorage`): usage by type with "Clear selected" /
//! "Clear all", per-chat "Clear", the "{size} freed on your device!"
//! result, and the limits ("Total size limit", "Clear files older than").
//! The cache is TDLib's: clearing is `optimizeStorage`, the limits are the
//! options of its storage optimizer.

use super::super::app::QiroApp;
use super::super::index_sliders::{StepSlider, StorageDrag};
use super::data_storage::format_storage_bytes;
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::data_settings::top_chats_by_size;
use qiro::lang::{keys, tr, tr_with, trn, trn_with};
use qiro::limit_steps::{keep_limit_index, size_limit_index};
use qiro::storage_limits::{StorageOptionValue, keep_label, options_for, size_limit_label};
use qiro::telegram::envelope::{StorageStats, storage_category_entries};

/// What the pending "Clear" confirmation will clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StorageClear {
    /// Every type TDLib considers re-downloadable.
    All,
    /// The ticked types.
    Selected,
    /// One chat's files (`0` = files that belong to no chat).
    Chat(i64),
}

fn subheading(title: &'static str) -> impl IntoElement {
    div()
        .id(format!("local-storage-heading-{title}"))
        .role(Role::Heading)
        .aria_label(title)
        .text_size(px(13.))
        .font_semibold()
        .child(title)
}

impl QiroApp {
    /// The whole local storage block for a loaded usage answer.
    pub(super) fn local_storage_section(
        &self,
        cx: &mut Context<Self>,
        stats: &StorageStats,
    ) -> Div {
        let session = self.session();
        let categories = storage_category_entries(stats);
        let mut section = div().flex().flex_col().gap_2();
        section = section.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_semibold()
                        .text_sm()
                        .child(tr(keys::LOCAL_STORAGE_DEVICE_TOTAL)),
                )
                .child(
                    div()
                        .text_sm()
                        .child(format_storage_bytes(stats.total_size)),
                ),
        );
        for category in &categories {
            let size_text = trn_with(
                keys::Q_OPS_FILES,
                category.count,
                &[("size", &(format_storage_bytes(category.size)).to_string())],
            );
            let row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .min_h(px(32.))
                .text_size(px(14.));
            let label = storage_type_label(category.file_type);
            let right = div()
                .text_size(px(13.))
                .text_color(cx.theme().muted_foreground)
                .child(size_text);
            section = section.child(match category.file_type {
                Some(file_type) => {
                    let checked = self.settings.storage_selected.contains(file_type);
                    row.child(
                        Checkbox::new(format!("local-storage-type-{file_type}"))
                            .label(label)
                            .checked(checked)
                            .on_click(cx.listener(move |this, &on: &bool, _, cx| {
                                if on {
                                    this.settings.storage_selected.insert(file_type);
                                } else {
                                    this.settings.storage_selected.remove(file_type);
                                }
                                this.settings.storage_confirm = None;
                                cx.notify();
                            })),
                    )
                    .child(right)
                }
                None => row.child(div().child(label)).child(right),
            });
        }
        let selected_size: i64 = categories
            .iter()
            .filter(|c| {
                c.file_type
                    .is_some_and(|t| self.settings.storage_selected.contains(t))
            })
            .map(|c| c.size)
            .sum();
        let clearing = session
            .as_ref()
            .is_some_and(|s| s.settings.storage_clear.is_clearing());
        let freed = session
            .as_ref()
            .and_then(|s| s.settings.storage_clear.freed());
        let actions =
            self.local_storage_actions(cx, &categories_selected(self), selected_size, clearing);
        section = section.child(self.setting_spot(&["data.clear_cache"], actions, cx));
        if clearing {
            section = section
                .child(div().text_sm().child(tr(keys::LOCAL_STORAGE_CLEARING)))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::LOCAL_STORAGE_CLEARING_ABOUT)),
                );
        } else if let Some(freed) = freed {
            section = section.child(
                div()
                    .id("local-storage-freed")
                    .role(Role::Label)
                    .aria_label(tr_with(
                        keys::Q_CORE_FREED_ON_YOUR_DEVICE,
                        &[("freed", &format_storage_bytes(freed).to_string())],
                    ))
                    .text_sm()
                    .child(tr_with(
                        keys::Q_CORE_FREED_ON_YOUR_DEVICE_2,
                        &[("freed", &format_storage_bytes(freed).to_string())],
                    )),
            );
        }
        section = section.child(
            div()
                .text_size(px(13.))
                .text_color(cx.theme().muted_foreground)
                .child(tr(keys::LOCAL_STORAGE_ABOUT)),
        );
        section = self.local_storage_chats(cx, section, stats, clearing);
        section.child(self.local_storage_limits(cx))
    }

    /// "Clear selected" / "Clear all", or the confirmation of one of them.
    fn local_storage_actions(
        &self,
        cx: &mut Context<Self>,
        selected: &[&'static str],
        selected_size: i64,
        clearing: bool,
    ) -> Div {
        let Some(pending) = self.settings.storage_confirm else {
            return div()
                .flex()
                .flex_wrap()
                .gap_2()
                .pt_2()
                .child(
                    Button::new("local-storage-clear-selected")
                        .label(tr(keys::LOCAL_STORAGE_CLEAR_SELECTED))
                        .secondary()
                        .rounded_full()
                        .disabled(selected.is_empty() || clearing)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings.storage_confirm = Some(StorageClear::Selected);
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("local-storage-clear-all")
                        .label(tr(keys::LOCAL_STORAGE_CLEAR))
                        .secondary()
                        .rounded_full()
                        .disabled(clearing)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings.storage_confirm = Some(StorageClear::All);
                            cx.notify();
                        })),
                );
        };
        let question = match pending {
            StorageClear::All => tr(keys::Q_OPS_CLEAR_ALL_CACHED_FILES).to_string(),
            StorageClear::Selected => {
                let kind = trn(keys::Q_LEFTOVERS_TYPE, selected.len() as i64);
                tr_with(
                    keys::Q_LEFTOVERS_CLEAR_SELECTED_SURE,
                    &[
                        ("count", &(selected.len()).to_string()),
                        ("kind", &kind),
                        ("size", &(format_storage_bytes(selected_size)).to_string()),
                    ],
                )
            }
            StorageClear::Chat(chat_id) => tr_with(
                keys::Q_OPS_CLEAR_THE_CACHED_FILES_OF,
                &[(
                    "storage_chat_title",
                    &(self.storage_chat_title(chat_id)).to_string(),
                )],
            ),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_sm().child(question))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("local-storage-clear-confirm")
                            .label(tr(keys::LOCAL_STORAGE_CLEAR_SOME))
                            .primary()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_storage_clear(cx);
                            })),
                    )
                    .child(
                        Button::new("local-storage-clear-cancel")
                            .label(tr(keys::Q_OPS_KEEP))
                            .ghost()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.storage_confirm = None;
                                cx.notify();
                            })),
                    ),
            )
    }

    /// DESIGN.md: chat lists show the chat's avatar (36 here); "Other
    /// chats" gets a grey folder circle.
    fn storage_chat_avatar(&self, chat_id: i64, title: &str, cx: &App) -> AnyElement {
        if chat_id == 0 {
            return div()
                .size(px(36.))
                .flex_none()
                .rounded_full()
                .bg(cx.theme().secondary)
                .into_any_element();
        }
        let roots = self.media_display_roots();
        let photo = self
            .session()
            .and_then(|s| s.chat_photo_path(qiro::ids::ChatId(chat_id)))
            .and_then(|path| qiro::local_path::sandboxed_display_path(path, &roots));
        crate::ui::chat_row::chat_avatar(title, photo.as_deref(), 36.).into_any_element()
    }

    fn storage_chat_title(&self, chat_id: i64) -> String {
        if chat_id == 0 {
            return tr(keys::Q_OPS_OTHER_CHATS).to_string();
        }
        self.session()
            .and_then(|s| s.chats.get(&chat_id).map(|c| c.title.clone()))
            .unwrap_or_else(|| format!("chat {chat_id}"))
    }

    /// Send the confirmed clear (`optimizeStorage`).
    pub(crate) fn run_storage_clear(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.settings.storage_confirm.take() else {
            return;
        };
        let (types, chats): (Vec<&'static str>, Vec<i64>) = match pending {
            StorageClear::All => (Vec::new(), Vec::new()),
            StorageClear::Selected => (
                self.settings.storage_selected.iter().copied().collect(),
                Vec::new(),
            ),
            StorageClear::Chat(chat_id) => (Vec::new(), vec![chat_id]),
        };
        let sent = if let Some(live) = self.live.as_mut() {
            // Send failures land on `data_storage_error`, shown on this
            // dialog (the S3 pattern).
            live.driver.clear_storage(&types, &chats).is_ok()
        } else if let Some(demo) = self.demo_session.as_mut() {
            demo.settings.storage_stats = Default::default();
            demo.settings.storage_clear = qiro::state::StorageClear::Freed(54_525_952);
            true
        } else {
            false
        };
        // The ticks go with a clear that went out; a refused one keeps them.
        if sent && pending == StorageClear::Selected {
            self.settings.storage_selected.clear();
        }
        cx.notify();
    }

    /// Largest chats, each with its own "Clear".
    fn local_storage_chats(
        &self,
        cx: &mut Context<Self>,
        section: Div,
        stats: &StorageStats,
        clearing: bool,
    ) -> Div {
        let chat_rows: Vec<(i64, i64, i32)> = stats
            .by_chat
            .iter()
            .map(|row| (row.chat_id, row.size, row.count))
            .collect();
        let top = top_chats_by_size(&chat_rows, 10);
        if top.is_empty() {
            return section;
        }
        // One row per chat: the name takes what is left and truncates, the
        // size and "Clear" keep their width, so nothing overlaps.
        let mut list = div()
            .id("local-storage-chats")
            .role(gpui_kit::Role::List)
            .aria_label(tr(keys::Q_OPS_STORAGE_BY_CHAT))
            .flex()
            .flex_col()
            .w_full();
        for (chat_id, size, count) in top {
            let title = if chat_id == 0 {
                tr(keys::Q_OPS_OTHER_CHATS_2).to_string()
            } else {
                self.storage_chat_title(chat_id)
            };
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .h(px(52.))
                    .px_2()
                    .rounded(px(16.))
                    .hover(|row| row.bg(cx.theme().secondary))
                    .child(self.storage_chat_avatar(chat_id, &title, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(15.))
                            .child(title),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .text_color(cx.theme().muted_foreground)
                            .child(trn_with(
                                keys::Q_OPS_FILES_2,
                                count,
                                &[("format_storage_bytes", format_storage_bytes(size).as_str())],
                            )),
                    )
                    .child(
                        Button::new(format!("local-storage-clear-chat-{chat_id}"))
                            .label(tr(keys::LOCAL_STORAGE_CLEAR_SOME))
                            .ghost()
                            .small()
                            .flex_none()
                            .disabled(clearing)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.storage_confirm = Some(StorageClear::Chat(chat_id));
                                cx.notify();
                            })),
                    ),
            );
        }
        section
            .child(subheading(tr(keys::RECENT_CHATS)))
            .child(list)
    }

    /// Start the two limit sliders on what TDLib reports. They are made
    /// once per visit (`open_data_storage` drops them).
    pub(in crate::ui) fn ensure_storage_sliders(&mut self, cx: &mut Context<Self>) {
        let sliders = &self.index_sliders;
        if sliders.contains(StepSlider::StorageSize) && sliders.contains(StepSlider::StorageKeep) {
            return;
        }
        let limits = self
            .session()
            .map(|s| s.settings.storage_limits)
            .unwrap_or_default();
        self.set_step_slider(
            StepSlider::StorageSize,
            size_limit_index(limits.size_limit()),
            cx,
        );
        self.set_step_slider(
            StepSlider::StorageKeep,
            keep_limit_index(limits.keep_for()),
            cx,
        );
    }

    /// tdesktop `setupLimits`: "Total size limit" and "Clear files older
    /// than" as sliders over tdesktop's steps. TDLib has no separate media
    /// limit, so that slider has no counterpart.
    pub(super) fn local_storage_limits(&self, cx: &mut Context<Self>) -> Div {
        let (size, keep) = self.storage_slider_limits(cx);
        let size_value =
            size.map_or_else(|| tr(keys::Q_OPS_NO_LIMIT).to_string(), size_limit_label);
        let keep_value = keep.map_or_else(
            || tr(keys::LOCAL_STORAGE_LIMIT_NEVER).to_string(),
            keep_label,
        );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(subheading(tr(keys::LOCAL_STORAGE_MANAGE_TITLE)))
            .children(
                self.step_slider_row(
                    StepSlider::StorageSize,
                    "local-storage-size-limit",
                    tr(keys::LOCAL_STORAGE_SIZE_LIMIT_TITLE).to_string(),
                    size_value,
                    cx,
                )
                .map(|row| self.setting_spot(&["data.size_limit"], row, cx)),
            )
            .children(
                self.step_slider_row(
                    StepSlider::StorageKeep,
                    "local-storage-time-limit",
                    tr(keys::LOCAL_STORAGE_TIME_LIMIT_TITLE).to_string(),
                    keep_value,
                    cx,
                )
                .map(|row| self.setting_spot(&["data.clear_older"], row, cx)),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::LOCAL_STORAGE_MAX_SIZE_ABOUT)),
            )
    }

    /// The release of a limit slider: send the limits both sliders are on.
    pub(in crate::ui) fn apply_storage_sliders(&mut self, cx: &mut Context<Self>) {
        let (size, keep) = self.storage_slider_limits(cx);
        let account = self.session().map(|s| s.account.clone());
        match (self.send_storage_limits(size, keep), account) {
            (Some(requests), Some(account)) => {
                self.index_sliders.storage = StorageDrag::Sent { account, requests };
            }
            // Not sent: the sliders show what was never asked for.
            _ => self.resync_storage_sliders(cx),
        }
        cx.notify();
    }

    /// Both sliders back on the limits TDLib holds.
    fn resync_storage_sliders(&mut self, cx: &mut Context<Self>) {
        self.index_sliders.storage = StorageDrag::Settled;
        self.forget_storage_sliders();
        self.ensure_storage_sliders(cx);
    }

    /// Per render of the page: once every request a release sent has been
    /// answered the drag is settled; if the save failed (the send, or TDLib
    /// refused), the sliders return to the limits TDLib holds.
    pub(in crate::ui) fn settle_storage_sliders(&mut self, cx: &mut Context<Self>) {
        let StorageDrag::Sent { account, requests } = &self.index_sliders.storage else {
            return;
        };
        let Some(session) = self.session().filter(|s| s.account == *account) else {
            self.index_sliders.storage = StorageDrag::Settled;
            return;
        };
        if requests
            .iter()
            .any(|id| session.requests.get(*id).is_some())
        {
            return;
        }
        let failed = session
            .settings
            .data_storage_save
            .error_of(qiro::state::StorageSaveKind::Limits)
            .is_some();
        if failed {
            self.resync_storage_sliders(cx);
        } else {
            self.index_sliders.storage = StorageDrag::Settled;
        }
    }

    /// Leaving the page with a drag that never released: its limits go now.
    pub(in crate::ui) fn apply_unreleased_storage_drag(&mut self) {
        let drag = std::mem::take(&mut self.index_sliders.storage);
        if let StorageDrag::Moved {
            account,
            size,
            keep,
        } = drag
            && self.session().is_some_and(|s| s.account == account)
        {
            self.send_storage_limits(size, keep);
        }
    }

    /// Send the limits: the requests the release waits for, or `None` when
    /// they did not go out. A refusal from TDLib comes later
    /// (`settle_storage_sliders`).
    fn send_storage_limits(
        &mut self,
        size: Option<i64>,
        keep: Option<i64>,
    ) -> Option<Vec<qiro::ids::RequestId>> {
        if let Some(live) = self.live.as_mut() {
            live.driver.set_storage_limits(size, keep).ok()
        } else if let Some(demo) = self.demo_session.as_mut() {
            for (name, value) in options_for(size, keep) {
                let value = match value {
                    StorageOptionValue::Boolean(on) => {
                        qiro::telegram::envelope::OptionValue::Boolean(on)
                    }
                    StorageOptionValue::Integer(n) => {
                        qiro::telegram::envelope::OptionValue::Integer(n)
                    }
                };
                demo.settings.storage_limits.apply_option(name, &value);
            }
            Some(Vec::new())
        } else {
            None
        }
    }
}

fn categories_selected(app: &QiroApp) -> Vec<&'static str> {
    app.settings.storage_selected.iter().copied().collect()
}

/// The category's name in the interface language.
fn storage_type_label(file_type: Option<&str>) -> &'static str {
    tr(match file_type {
        Some("fileTypePhoto") => keys::MEDIA_TYPE_PHOTOS,
        Some("fileTypeVideo") => keys::MEDIA_TYPE_VIDEOS,
        Some("fileTypeVoiceNote") => keys::RIGHTS_CHAT_VOICE_MESSAGES,
        Some("fileTypeVideoNote") => keys::RIGHTS_CHAT_VIDEO_MESSAGES,
        Some("fileTypeDocument") => keys::MEDIA_TYPE_FILES,
        Some("fileTypeAudio") => keys::Q_MEDIA_SHARED_TAB_MUSIC,
        Some("fileTypeAnimation") => keys::MEDIA_ANIMATION_TITLE,
        Some("fileTypeSecret") => keys::Q_OPS_STORAGE_TYPE_SECRET,
        Some("fileTypeThumbnail") => keys::Q_OPS_STORAGE_TYPE_THUMBS,
        Some("fileTypeSticker") => keys::Q_OPS_STORAGE_TYPE_STICKERS,
        Some("fileTypeProfilePhoto") => keys::Q_OPS_STORAGE_TYPE_AVATARS,
        Some("fileTypeWallpaper") => keys::Q_OPS_STORAGE_TYPE_WALLPAPERS,
        _ => keys::Q_OPS_STORAGE_TYPE_OTHER,
    })
}
