//! B10: profile and contact panels — copyable detail rows, edit / share
//! contact, birthday, personal channel, private note, groups in common,
//! similar channels and the profile photo gallery. Behaviour follows
//! tdesktop's `info_profile_actions.cpp`, `edit_contact_box.cpp` and
//! `window_peer_menu.cpp` (see `docs/decisions/codex-profile-panels.md`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_row::chat_avatar;
use super::chat_theme::accent;
use super::dialogs::{BirthdayDialog, EditContactDialog, ProfileDialog};
use super::group_panels::format_phone;
use super::pressable::profile_row;
use super::shell::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, trn};
use qiro::local_path::sandboxed_display_path;
use qiro::profile_forms::{
    PersonalPhotoMode, PhotoReportReason, is_profile_photo_file, parse_birthday, profile_link,
    unofficial_warning_text,
};
use qiro::state::{ProfileChatsFetch, ProfileChatsKind};

/// A copy action: the text for the clipboard, the context-menu label and
/// the toast shown afterwards.
#[derive(Clone)]
pub(super) struct CopyAction {
    pub(super) text: String,
    pub(super) menu: &'static str,
    pub(super) toast: &'static str,
}

/// A context menu with one item per copy action (tdesktop's profile rows:
/// Copy Username, Copy Link).
pub(super) fn copy_menu<'a>(
    mut menu: PopupMenu,
    owner: &gpui_kit::WeakEntity<QiroApp>,
    actions: impl IntoIterator<Item = &'a CopyAction>,
) -> PopupMenu {
    for copy in actions {
        let owner = owner.clone();
        let copy = copy.clone();
        menu = menu.item(PopupMenuItem::new(copy.menu).on_click(move |_, _, cx| {
            let _ = owner.update(cx, |this, cx| {
                this.copy_profile_text(&copy.text, copy.toast, cx);
            });
        }));
    }
    menu
}

impl QiroApp {
    /// Copy `text` and say so in the status toast (tdesktop shows
    /// "Phone number copied to clipboard" and friends).
    pub(super) fn copy_profile_text(&mut self, text: &str, toast: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        self.set_note(StatusNote::info(toast));
        cx.notify();
    }

    /// Share this contact and Edit contact, first in a person's actions
    /// card (tdesktop `ActionsFiller::fillUserActions`: share when the
    /// phone is known, then edit for a contact).
    pub(super) fn profile_contact_rows(
        &self,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        let Some(session) = self.session() else {
            return rows;
        };
        let Some(user) = session.user(user_id) else {
            return rows;
        };
        if session.my_user_id == Some(user_id) || user.is_bot {
            return rows;
        }
        if !user.phone_number.is_empty() {
            rows.push(
                crate::ui::pressable::profile_row(
                    "info-panel-share-contact",
                    gpui_kit::assets::IconName::Share2,
                    tr(keys::INFO_SHARE_CONTACT),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_share_contact_dialog(user_id, cx);
                }))
                .into_any_element(),
            );
        }
        if user.is_contact {
            rows.push(
                crate::ui::pressable::profile_row(
                    "info-panel-edit-contact",
                    gpui_kit::assets::IconName::Pencil,
                    tr(keys::INFO_EDIT_CONTACT),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_edit_contact_dialog(user_id, window, cx);
                }))
                .test_support()
                .into_any_element(),
            );
        }
        rows
    }

    /// tdesktop's divider note under the cover when the user runs an
    /// unofficial client (`AddUnofficialSecurityRiskWarning`).
    pub(super) fn unofficial_client_warning(
        &self,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        if session.my_user_id == Some(user_id)
            || !session
                .user_full_info(user_id)
                .is_some_and(|info| info.extras.uses_unofficial_app)
        {
            return None;
        }
        let first = session.user(user_id)?.first_name.clone();
        let danger = cx.theme().danger;
        Some(
            div()
                .id(("info-unofficial-warning", user_id as u64))
                .flex()
                .items_start()
                .gap_2()
                .w_full()
                .p_3()
                .rounded(px(16.))
                .bg(danger.opacity(0.1))
                .child(
                    gpui_kit::component::Icon::new(IconName::TriangleAlert)
                        .size_4()
                        .text_color(danger)
                        .flex_shrink_0()
                        .mt_0p5(),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .child(unofficial_warning_text(&first)),
                )
                .into_any_element(),
        )
    }

    /// A tappable chat row (avatar and title) for the in-panel lists.
    fn profile_chat_row(
        &self,
        id_prefix: &'static str,
        chat_id: i64,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let chat = session.chats.get(&chat_id)?;
        let title = chat.title.clone();
        let roots = self.media_display_roots();
        let photo = session
            .chat_photo_path(ChatId(chat_id))
            .and_then(|path| sandboxed_display_path(path, &roots));
        Some(
            div()
                .id((id_prefix, chat_id.unsigned_abs()))
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .px_2()
                .py_1p5()
                .rounded(px(16.))
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .aria_label(title.clone())
                .tab_index(0)
                .hover(|style| style.bg(cx.theme().secondary))
                .child(chat_avatar(&title, photo.as_deref(), 32.))
                .child(
                    div()
                        .text_sm()
                        .truncate()
                        .child(super::bidi_line::name_line(title)),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.dismiss_profile_modal();
                    this.select_listed_chat(ChatId(chat_id), window, cx);
                }))
                .into_any_element(),
        )
    }

    /// A titled list of chats from a `profile_chat_lists` entry: the rows
    /// once loaded, a Retry row when the fetch failed, nothing while it is
    /// loading (or empty).
    fn profile_chat_list_section(
        &self,
        kind: ProfileChatsKind,
        key: i64,
        title: String,
        id_prefix: &'static str,
        retry_id: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let heading = div()
            .px_2()
            .text_xs()
            .font_semibold()
            .text_color(cx.theme().muted_foreground)
            .child(title);
        match session.users_state.profile_chat_lists.get(&(kind, key))? {
            ProfileChatsFetch::Loaded { ids, .. } => {
                let rows: Vec<AnyElement> = ids
                    .iter()
                    .filter_map(|id| self.profile_chat_row(id_prefix, *id, cx))
                    .collect();
                (!rows.is_empty()).then(|| {
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .gap_0p5()
                        .pt_2()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .child(heading)
                        .children(rows)
                        .into_any_element()
                })
            }
            ProfileChatsFetch::Failed(_) => Some(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap_0p5()
                    .pt_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(heading)
                    .child(
                        profile_row(
                            retry_id,
                            IconName::RotateCw,
                            tr(keys::Q_PEOPLE_COULDNT_LOAD_RETRY),
                            false,
                            cx,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.retry_profile_chats(kind, key, cx);
                        })),
                    )
                    .into_any_element(),
            ),
            ProfileChatsFetch::Loading(_) => None,
        }
    }

    /// "Similar channels" on a channel profile.
    pub(super) fn similar_channels_section(
        &self,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let list = self.profile_chat_list_section(
            ProfileChatsKind::SimilarChats,
            chat_id.0,
            tr(keys::Q_PEOPLE_SIMILAR_CHANNELS).into(),
            "info-similar-channel",
            "info-similar-channels-retry",
            cx,
        )?;
        Some(match self.similar_unlock(chat_id, cx) {
            Some(unlock) => div()
                .flex()
                .flex_col()
                .w_full()
                .child(list)
                .child(unlock)
                .into_any_element(),
            None => list,
        })
    }

    /// Forget a failed list and ask again.
    pub(super) fn retry_profile_chats(
        &mut self,
        kind: ProfileChatsKind,
        key: i64,
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = self.live.as_mut() {
            let lists = &mut live.driver.session.users_state.profile_chat_lists;
            let failed = lists.remove(&(kind, key));
            let sent = match kind {
                ProfileChatsKind::GroupsInCommon => live.driver.fetch_groups_in_common(key),
                ProfileChatsKind::SimilarChats => live.driver.fetch_similar_chats(ChatId(key)),
                ProfileChatsKind::SuitablePersonalChats => {
                    live.driver.fetch_suitable_personal_chats()
                }
                ProfileChatsKind::SuitableDiscussionChats => {
                    live.driver.fetch_suitable_discussion_chats()
                }
                ProfileChatsKind::SuitableCommunityChats => {
                    live.driver.fetch_suitable_community_chats()
                }
            };
            // Nothing went out (offline, closed sender): the failure and
            // its Retry stay.
            if !matches!(sent, Ok(Some(_)))
                && let Some(failed) = failed
            {
                live.driver
                    .session
                    .users_state
                    .profile_chat_lists
                    .entry((kind, key))
                    .or_insert(failed);
            }
        }
        cx.notify();
    }

    // ===================== profile photos =====================

    /// "Set as My Photo" under a suggested profile photo
    /// (`setProfilePhoto` with the suggestion's `chatPhoto.id`).
    pub(super) fn accept_suggested_photo(&mut self, photo_id: i64, cx: &mut Context<Self>) {
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(
                keys::Q_PEOPLE_PROFILE_PHOTO_CHANGES_NEED_A,
            )));
            cx.notify();
            return;
        };
        match live.driver.set_profile_photo_previous(photo_id) {
            Ok(_) => self.set_note(StatusNote::silent(tr(keys::Q_PEOPLE_PROFILE_PHOTO_UPDATED))),
            Err(_) => self.set_note(StatusNote::error(tr(
                keys::Q_PEOPLE_COULDNT_REACH_TELEGRAM_TRY_AGAIN,
            ))),
        }
        cx.notify();
    }

    /// "Set Profile Photo" and "Suggest Profile Photo": pick an image, then
    /// confirm. "Reset to Original" goes straight to the confirmation.
    pub(super) fn start_personal_photo(
        &mut self,
        user_id: i64,
        mode: PersonalPhotoMode,
        cx: &mut Context<Self>,
    ) {
        if !mode.needs_file() {
            self.open_profile_dialog(ProfileDialog::PersonalPhoto {
                user_id,
                mode,
                path: None,
            });
            cx.notify();
            return;
        }
        // The box under the picker (Edit contact stays up; Add contact has
        // closed): the answer opens the confirm step only over that same
        // box (its kind and person, not another person's Edit contact), and
        // only then names a box host, so a cancelled picker leaves none.
        let under = self
            .dialogs
            .profile_dialog
            .as_ref()
            .map(ProfileDialog::owner);
        let window = self.asking_window_or_last_press();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(mode.title().into()),
        });
        // The user id is the account's own: a picker answered after a
        // switch opens nothing on the account switched to.
        let asked_on = self.session().map(|session| session.account.clone());
        self.spawn_screen(cx, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picker.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    if this.session().map(|session| &session.account) != asked_on.as_ref() {
                        return;
                    }
                    if !is_profile_photo_file(&path) {
                        this.set_note(StatusNote::silent(tr(keys::Q_PEOPLE_CHOOSE_A_JPEG_PNG_OR)));
                        cx.notify();
                        return;
                    }
                    let now = this
                        .dialogs
                        .profile_dialog
                        .as_ref()
                        .map(ProfileDialog::owner);
                    if now != under {
                        return;
                    }
                    this.as_asked_by(window, |this| {
                        this.open_profile_dialog(ProfileDialog::PersonalPhoto {
                            user_id,
                            mode,
                            path: Some(path.to_string_lossy().into_owned()),
                        });
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    // ===================== dialogs =====================
}

crate::ui::shell::register_dialogs! {
    /// B10: profile and contact panel dialogs.
    ProfilePanel => DialogSpec::new(
        6100,
        |app| app.dialogs.profile_dialog.is_some(),
        QiroApp::build_profile_panel_dialog,
    )
    .close(|app, _, cx| app.close_profile_dialog(cx)),
}

/// Qiro: section cards sit this far from the box edge and each other.
const PROFILE_SECTION_INSET: f32 = 14.;
const PROFILE_SECTION_GAP: f32 = 8.;
/// Qiro `infoProfileTopBarActionButtonsPadding`: the cover's side margin.
const PROFILE_COVER_SIDE: f32 = 18.;

/// The profile's cover: photo, name, status, buttons and pills straight on
/// the box (Qiro draws no card here); a caller paints a worn gift's
/// backdrop over the whole of it.
pub(in crate::ui) fn profile_top_card(_cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_4()
        .w_full()
        .px(px(PROFILE_COVER_SIDE))
        .pt(px(24.))
        .pb(px(10.))
        // mokaGram rounds the cover's bottom like its cards (card radius).
        .rounded_b(px(22.))
}

/// The fill of the cover's buttons and pills (Qiro `TopBar`): on a
/// coloured cover its colour darkened by 16 %, else the card fill at 84 %.
pub(in crate::ui) fn profile_tile_fill(tinted: bool, cx: &App) -> Hsla {
    if tinted {
        gpui_kit::black().opacity(0.16)
    } else {
        Into::<Hsla>::into(cx.theme().tokens.group_box).opacity(0.84)
    }
}

/// The column of section cards under the top card.
pub(in crate::ui) fn profile_sections() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(PROFILE_SECTION_GAP))
        .w_full()
        .px(px(PROFILE_SECTION_INSET))
        .pb(px(PROFILE_SECTION_INSET))
}

/// Top card over the sections; Qiro leaves 12 under the cover.
pub(in crate::ui) fn profile_stack(top: Div, sections: Div) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .w_full()
        .child(top)
        .child(sections)
        .into_any_element()
}

mod about_text;
pub(super) mod action_row;
mod birthday_wheel;
pub(super) mod bot_blocks;
pub(super) mod bot_rows;
#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod bot_rows_tests;
mod change_phone_dialog;
pub(in crate::ui) mod common_groups;
pub(in crate::ui) mod contact_photo_rows;
mod details_card;
mod disable_sharing;
mod edit_contact_save;
mod more_menu;
mod mute_bell;
mod photo_delete;
mod photo_viewer;
pub(in crate::ui) use photo_viewer::PendingGallery;
#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod edit_contact_note_tests;
mod profile_saving;
mod sharing_request_box;
mod submit_personal_photo;

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod about_text_tests;
#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod action_row_tests;

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod common_groups_tests;
#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod photo_viewer_tests;

/// A pill under the profile's action buttons (Qiro `info_profile_pills`:
/// the song, the balance): height 22, icon, one line, a chevron at the end.
pub(in crate::ui) fn profile_pill(
    id: impl Into<ElementId>,
    icon: Option<gpui_kit::assets::IconName>,
    content: impl IntoElement,
    fill: Hsla,
    cx: &App,
) -> Stateful<Div> {
    let hover = crate::ui::pressable::hover_fill(cx.theme());
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(22.))
        .pl(px(9.))
        .pr(px(7.))
        .min_w_0()
        .overflow_hidden()
        .rounded_full()
        .bg(fill)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .text_size(px(13.))
        .when_some(icon, |this, icon| {
            this.child(
                gpui_kit::component::Icon::new(icon)
                    .size(px(15.))
                    .flex_none(),
            )
        })
        .child(
            div()
                .flex()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(content),
        )
        .child(div().flex_none().child("›"))
}
