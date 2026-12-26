//! edit-profile dialog + actions.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::shell::{DialogKind, QiroShell};
use super::*;
use crate::ui::settings_window::rows;
use crate::ui::status_note::StatusNote;
use crate::ui::user_error::user_error_for;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::switch_row::SwitchRowExt as _;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::lang::{keys, tr};
use qiro::state::{RequestPurpose, Session};
use qiro::telegram::client::copy_and_parse;
use qiro::telegram::envelope::UsernameCheckResult;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
/// `ReadyBotProfile` fixture (Slice B2): like `apply_ready_bot_chat`,
/// plus an armed `bot_start_params` entry (START button), a re-fetched
/// `userFullInfo` whose `botInfo` carries a menu button and a
/// privacy-policy URL, and a loaded `getBotSimilarBots` answer with two
/// similar bots.
/// Slice A5: seeds the current user (id 777) with a name, two active
/// usernames, one disabled username, a bio, and a profile-photo id, so
/// the "Edit profile" dialog renders populated sections (injected, no
/// live Telegram).
pub(super) fn apply_ready_profile_edit(
    session: &mut Session,
    sink: &Arc<MemorySink>,
    seq: &AtomicU64,
) {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    session.my_user_id = Some(777);
    let info_extra = session.request_for_user(RequestPurpose::GetUserFullInfo, 777);
    let jsons = [
        r#"{"@type":"updateUser","user":{"id":777,"first_name":"Demo","last_name":"Viewer","usernames":{"@type":"usernames","active_usernames":["demoviewer","demoviewer_alt"],"disabled_usernames":["oldhandle"],"editable_username":"demoviewer","collectible_usernames":[]},"phone_number":"+15550100131","profile_accent_color_id":3,"profile_background_custom_emoji_id":0,"type":{"@type":"userTypeRegular"}}}"#.to_string(),
        format!(
            r#"{{"@type":"userFullInfo","@extra":"{}","bio":{{"@type":"formattedText","text":"Qiro profile slice demo — bio, usernames and photo id are injected.","entities":[]}},"photo":{{"@type":"chatPhoto","id":555001,"sizes":[]}},"block_list":null,"birthdate":null,"bot_info":null}}"#,
            info_extra.0,
        ),
        // Slice A12: seed the accent palette so the dialog shows swatches.
        r#"{"@type":"updateProfileAccentColors","colors":[{"@type":"profileAccentColor","id":1,"light_theme_colors":{"@type":"profileAccentColors","palette_colors":[16749055],"background_colors":[],"story_colors":[]},"dark_theme_colors":{"@type":"profileAccentColors","palette_colors":[16749055],"background_colors":[],"story_colors":[]}},{"@type":"profileAccentColor","id":3,"light_theme_colors":{"@type":"profileAccentColors","palette_colors":[43776],"background_colors":[],"story_colors":[]},"dark_theme_colors":{"@type":"profileAccentColors","palette_colors":[43776],"background_colors":[],"story_colors":[]}},{"@type":"profileAccentColor","id":5,"light_theme_colors":{"@type":"profileAccentColors","palette_colors":[255],"background_colors":[],"story_colors":[]},"dark_theme_colors":{"@type":"profileAccentColors","palette_colors":[255],"background_colors":[],"story_colors":[]}}],"available_accent_color_ids":[1,3,5]}"#.to_string(),
    ];
    for json in jsons {
        if let Some(owned) = copy_and_parse(&json, seq, &dyn_sink) {
            session.apply(owned);
        }
    }
}

impl QiroApp {
    /// kit Phase 2 (redo): edit profile hosted in a kit `Dialog` via
    /// `window.open_dialog`. Esc / backdrop / ✕ clear state via `on_close`.
    pub(super) fn build_edit_profile_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::EditProfile, |this, _, cx| {
                this.close_edit_profile_dialog(cx);
            });
        app.update(cx, |this, cx| {
            let focus = this
                .dialogs
                .edit_profile_dialog
                .as_ref()
                .and_then(|d| d.focus);
            let dialog = dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(tr(match focus {
                    None => keys::Q_PEOPLE_EDIT_PROFILE,
                    Some(ProfileField::Name) => keys::Q_PEOPLE_EDIT_NAME_TITLE,
                    Some(ProfileField::Bio) => keys::INFO_BIO_LABEL,
                    Some(ProfileField::Username) => keys::INFO_USERNAME_LABEL,
                    Some(ProfileField::Photo) => keys::PROFILE_SET_PHOTO_BUTTON,
                })));
            let dialog = if focus.is_some() {
                dialog.w(px(400.))
            } else {
                dialog
            };
            this.photo_sources_prepare_render(cx);
            let Some(body) = this.edit_profile_dialog_body(cx) else {
                return dialog.on_close(on_close);
            };
            let can_save = if focus == Some(ProfileField::Username) {
                true
            } else {
                this.profile_form_can_save(cx)
            };
            let saving = this
                .dialogs
                .edit_profile_dialog
                .as_ref()
                .is_some_and(|dialog| {
                    dialog
                        .save
                        .is_sending(this.session().map(|session| &session.requests))
                });
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .flex_wrap_reverse()
                // The photo box has only its panel's own buttons.
                .when(focus == Some(ProfileField::Photo), |footer| footer.hidden())
                .child(
                    Button::new("edit-profile-cancel")
                        .label(tr(keys::CANCEL))
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_edit_profile_dialog(cx);
                            this.close_kit_dialog_if_done(DialogKind::EditProfile, window, cx);
                        })),
                )
                .child(
                    Button::new("edit-profile-save")
                        .label(tr(keys::SETTINGS_SAVE))
                        .primary()
                        .loading(saving)
                        .disabled(!can_save || saving)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if focus == Some(ProfileField::Username) {
                                this.save_focused_username(cx);
                            } else {
                                this.save_profile_form(cx);
                            }
                            this.close_kit_dialog_if_done(DialogKind::EditProfile, window, cx);
                        })),
                );
            dialog
                .content(crate::ui::shell::scrollable_dialog_content({
                    // `content` needs an `Fn` closure, but the body is built once
                    // per dialog render — hand it over through a one-shot cell.
                    let body = Rc::new(Cell::new(Some(body.into_any_element())));
                    move |content, _, _| {
                        let body = body.take().unwrap_or_else(|| div().into_any_element());
                        content.child(body)
                    }
                }))
                .footer(footer)
                .on_close(on_close)
        })
    }

    /// Edit profile: the Settings "Account" page, in place of the old
    /// whole-profile box.
    pub(super) fn open_account_page(&mut self, cx: &mut Context<Self>) {
        self.dismiss_profile_modal();
        self.open_settings(Some(qiro::settings_catalog::Page::Account), cx);
    }

    /// A5: open the edit-profile dialog prefilled from the current user
    /// (the profile edit UI entry point, `parity:auth-edit-name`). The
    /// editable username (not just the primary) prefills the username
    /// field, since that is what `setUsername` changes.
    pub(super) fn open_edit_profile_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = self.session().and_then(|s| s.my_user_id);
        let Some(me) = me else {
            return;
        };
        let (first, last, bio, username) = self
            .session()
            .and_then(|s| s.user(me))
            .map(|u| {
                let bio = self
                    .session()
                    .and_then(|s| s.user_full_info(me))
                    .map(|i| i.bio.clone())
                    .unwrap_or_default();
                (
                    u.first_name.clone(),
                    u.last_name.clone(),
                    bio,
                    u.editable_username.clone(),
                )
            })
            .unwrap_or_default();
        // A box still open (another entry point opened Profile again) ends
        // first: its operation's answer is no longer waited for, and the
        // username check starts over with the new box.
        self.close_edit_profile_dialog(cx);
        self.dialogs.edit_profile_dialog = Some(EditProfileDialog::new(
            window, cx, &first, &last, &bio, &username,
        ));
        self.open_box(DialogKind::EditProfile);
        if let Some(dialog) = &self.dialogs.edit_profile_dialog {
            dialog
                .first_name_input
                .update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }

    /// Qiro: the account page's name, bio and username rows each open
    /// a small box with only that field.
    pub(super) fn open_profile_field(
        &mut self,
        field: ProfileField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_edit_profile_dialog(window, cx);
        let Some(dialog) = self.dialogs.edit_profile_dialog.as_mut() else {
            return;
        };
        dialog.focus = Some(field);
        let input = match field {
            ProfileField::Name => dialog.first_name_input.clone(),
            ProfileField::Bio => dialog.bio_input.clone(),
            ProfileField::Username => dialog.username_input.clone(),
            ProfileField::Photo => return,
        };
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// The username box's Save: an unchanged or checked name is set (the
    /// box closes when TDLib agrees), any other is checked first.
    fn save_focused_username(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = &self.dialogs.edit_profile_dialog else {
            return;
        };
        let username = dialog.username_text(cx);
        let editable = self
            .session()
            .and_then(|s| s.my_user_id)
            .and_then(|me| self.session().and_then(|s| s.user(me)))
            .map(|u| u.editable_username.clone())
            .unwrap_or_default();
        if username == editable {
            self.close_edit_profile_dialog(cx);
            return;
        }
        let available = self
            .session()
            .and_then(|s| s.users_state.username_check.verdict_for(&username))
            == Some(UsernameCheckResult::Available);
        if username.is_empty() || available {
            if let Some(dialog) = self.dialogs.edit_profile_dialog.as_mut() {
                dialog.close_on_username = true;
            }
            self.submit_profile_username(cx);
        } else {
            self.check_profile_username(cx);
        }
    }

    /// The photo box closes once its camera or emoji panel has: a shot
    /// or an emoji went on to the crop, or Back was pressed.
    pub(super) fn close_finished_photo_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let done = self
            .dialogs
            .edit_profile_dialog
            .as_ref()
            .is_some_and(|d| d.focus == Some(ProfileField::Photo))
            && !self.dialogs.profile_photo_sources.is_open();
        if done {
            self.close_edit_profile_dialog(cx);
            self.close_kit_dialog_if_done(DialogKind::EditProfile, window, cx);
        }
    }

    pub(super) fn close_edit_profile_dialog(&mut self, cx: &mut Context<Self>) {
        // A camera goes with the box; a file or clipboard pick stays.
        self.dialogs.profile_photo_sources.close_panel();
        let waiting = self
            .dialogs
            .edit_profile_dialog
            .take()
            .and_then(|dialog| dialog.op.in_flight());
        if let Some(session) = self.session_mut() {
            if let Some(id) = waiting {
                session.acks.forget(id);
            }
            // The check belongs to the box: it goes with it.
            session.users_state.username_check = Default::default();
        }
        cx.notify();
    }

    /// A username or photo operation of the box went out as `request` (`None`:
    /// it did not). It replaces the one before: that one's answer is no
    /// longer waited for and its refusal no longer shown.
    pub(super) fn begin_profile_op(&mut self, request: Option<qiro::ids::RequestId>) {
        let old = match self.screen.dialogs.edit_profile_dialog.as_mut() {
            Some(dialog) => std::mem::replace(
                &mut dialog.op,
                request.map_or(SectionOp::Idle, SectionOp::Sending),
            )
            .in_flight(),
            None => None,
        };
        let has_dialog = self.screen.dialogs.edit_profile_dialog.is_some();
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if let Some(id) = old {
            live.driver.session.acks.forget(id);
        }
        if let Some(id) = request.filter(|_| has_dialog) {
            live.driver.session.acks.expect(id);
        }
    }

    /// Poll-loop half: the box's section operation leaves `Sending` on its
    /// own answer.
    pub(in crate::ui) fn settle_profile_op(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let Some(dialog) = self.screen.dialogs.edit_profile_dialog.as_mut() else {
            return false;
        };
        if !dialog.op.settle(&mut live.driver.session.acks) {
            return false;
        }
        if dialog.close_on_username && dialog.op == SectionOp::Idle {
            self.close_edit_profile_dialog(cx);
        } else if let Some(dialog) = self.screen.dialogs.edit_profile_dialog.as_mut() {
            dialog.close_on_username = false;
        }
        cx.notify();
        true
    }

    /// A5: `checkChatUsername` for the typed username (the private chat
    /// with self is the documented check target for the current user's
    /// own username).
    pub(super) fn check_profile_username(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = &self.dialogs.edit_profile_dialog else {
            return;
        };
        let username = dialog.username_text(cx);
        if username.is_empty() {
            self.set_note(StatusNote::silent(tr(
                keys::Q_PEOPLE_ENTER_A_USERNAME_TO_CHECK,
            )));
            cx.notify();
            return;
        }
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(
                keys::Q_PEOPLE_DEMO_MODE_PROFILE_EDITS_NEED,
            )));
            cx.notify();
            return;
        };
        let sent = live.driver.check_username(&username);
        self.begin_profile_op(sent.as_ref().ok().copied());
        if let Err(err) = sent {
            self.set_note(StatusNote::error(user_error_for(
                keys::Q_NOTES_FAILED_USERNAME_CHECK,
                &err,
            )));
        }
        cx.notify();
    }

    /// A5: `setUsername` from the dialog. A changed non-empty username
    /// needs a fresh "Available" check first (TGX gates its Done button
    /// the same way); an empty value removes the username.
    pub(super) fn submit_profile_username(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = &self.dialogs.edit_profile_dialog else {
            return;
        };
        let username = dialog.username_text(cx);
        let editable = self
            .session()
            .and_then(|s| s.my_user_id)
            .and_then(|me| self.session().and_then(|s| s.user(me)))
            .map(|u| u.editable_username.clone())
            .unwrap_or_default();
        let checked_ok = self
            .session()
            .and_then(|s| s.users_state.username_check.verdict_for(&username))
            .is_some_and(|result| result == UsernameCheckResult::Available);
        if !username.is_empty() && username != editable && !checked_ok {
            self.set_note(StatusNote::silent(tr(
                keys::Q_PEOPLE_CHECK_AVAILABILITY_FIRST_THE_TEXT,
            )));
            cx.notify();
            return;
        }
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(
                keys::Q_PEOPLE_DEMO_MODE_PROFILE_EDITS_NEED,
            )));
            cx.notify();
            return;
        };
        let sent = live.driver.set_username(&username);
        self.begin_profile_op(sent.as_ref().ok().copied());
        match sent {
            Ok(_) => self.set_note(StatusNote::silent(tr(
                keys::Q_PEOPLE_USERNAME_UPDATE_REQUESTED,
            ))),
            Err(err) => self.set_note(StatusNote::error(user_error_for(
                keys::Q_NOTES_FAILED_SET_USERNAME,
                &err,
            ))),
        }
        cx.notify();
    }

    /// A5: move an active username one slot up/down via
    /// `reorderActiveUsernames` (the schema takes the full new order).
    pub(super) fn move_profile_username(
        &mut self,
        username: &str,
        up: bool,
        cx: &mut Context<Self>,
    ) {
        let order: Vec<String> = self
            .session()
            .and_then(|s| s.my_user_id)
            .and_then(|me| self.session().and_then(|s| s.user(me)))
            .map(|u| u.active_usernames.clone())
            .unwrap_or_default();
        let Some(pos) = order.iter().position(|u| u == username) else {
            return;
        };
        let swap = if up {
            pos.checked_sub(1)
        } else {
            pos.checked_add(1).filter(|&i| i < order.len())
        };
        let Some(swap) = swap else {
            return;
        };
        let mut new_order = order;
        new_order.swap(pos, swap);
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(
                keys::Q_PEOPLE_DEMO_MODE_PROFILE_EDITS_NEED,
            )));
            cx.notify();
            return;
        };
        let sent = live.driver.reorder_active_usernames(&new_order);
        self.begin_profile_op(sent.as_ref().ok().copied());
        if let Err(err) = sent {
            self.set_note(StatusNote::error(user_error_for(
                keys::Q_NOTES_FAILED_REORDER_USERNAMES,
                &err,
            )));
        }
        cx.notify();
    }

    /// A5: `toggleUsernameIsActive` for one of the user's usernames.
    pub(super) fn toggle_profile_username(
        &mut self,
        username: &str,
        is_active: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(
                keys::Q_PEOPLE_DEMO_MODE_PROFILE_EDITS_NEED,
            )));
            cx.notify();
            return;
        };
        let sent = live.driver.toggle_username_is_active(username, is_active);
        self.begin_profile_op(sent.as_ref().ok().copied());
        match sent {
            Ok(_) => self.set_note(StatusNote::silent(tr(
                keys::Q_PEOPLE_USERNAME_UPDATE_REQUESTED,
            ))),
            Err(err) => self.set_note(StatusNote::error(user_error_for(
                keys::Q_NOTES_FAILED_USERNAME_TOGGLE,
                &err,
            ))),
        }
        cx.notify();
    }

    /// A username of the account: its state under it, the arrows that move
    /// an active one, and the switch that shows or hides it. The editable one
    /// can't be hidden (schema 1.8.67, line 14835).
    fn profile_username_row(
        &self,
        (i, active): (usize, usize),
        name: &str,
        is_active: bool,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let muted = cx.theme().muted_foreground;
        let arrow = |up: bool, cx: &mut Context<Self>| {
            let name = name.to_string();
            let (id, icon, label) = if up {
                ("up", IconName::ChevronUp, keys::Q_PEOPLE_USERNAME_MOVE_UP)
            } else {
                (
                    "down",
                    IconName::ChevronDown,
                    keys::Q_PEOPLE_USERNAME_MOVE_DOWN,
                )
            };
            Button::new(format!("edit-profile-{id}-{i}"))
                .icon(icon)
                .ghost()
                .rounded_full()
                .size(px(32.))
                .accessibility_label(tr(label))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.move_profile_username(&name, up, cx);
                }))
        };
        let toggled = name.to_string();
        div()
            .flex()
            .items_center()
            .gap_1()
            .min_h(px(48.))
            .pl(px(14.))
            .pr(px(10.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .when(!is_active, |this| this.text_color(muted))
                            .child(format!("@{name}")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(tr(qiro::group_type::username_row_status(false, is_active))),
                    ),
            )
            .when(is_active && i > 0, |this| this.child(arrow(true, cx)))
            .when(is_active && i + 1 < active, |this| {
                this.child(arrow(false, cx))
            })
            .child(
                Switch::new(format!("edit-profile-username-{i}"))
                    .checked(is_active)
                    .disabled(editable)
                    .accessibility_label(format!("@{name}"))
                    .on_click(cx.listener(move |this, &on, _, cx| {
                        this.toggle_profile_username(&toggled, on, cx);
                    })),
            )
            .switch_row()
    }

    /// A5: `deleteProfilePhoto` for the current photo (`chatPhoto.id`
    /// from the cached user full info).
    pub(super) fn remove_profile_photo(&mut self, cx: &mut Context<Self>) {
        let photo_id = self
            .session()
            .and_then(|s| s.my_user_id)
            .and_then(|me| self.session().and_then(|s| s.user_full_info(me)))
            .and_then(|info| info.photo_id);
        let Some(photo_id) = photo_id else {
            self.set_note(StatusNote::silent(tr(
                keys::Q_PEOPLE_NO_PROFILE_PHOTO_TO_REMOVE,
            )));
            cx.notify();
            return;
        };
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(
                keys::Q_PEOPLE_DEMO_MODE_PROFILE_EDITS_NEED,
            )));
            cx.notify();
            return;
        };
        let sent = live.driver.delete_profile_photo(photo_id);
        self.begin_profile_op(sent.as_ref().ok().copied());
        match sent {
            Ok(_) => self.set_note(StatusNote::silent(tr(
                keys::Q_PEOPLE_PHOTO_REMOVAL_REQUESTED,
            ))),
            Err(err) => self.set_note(StatusNote::error(user_error_for(
                keys::Q_NOTES_FAILED_REMOVE_PHOTO,
                &err,
            ))),
        }
        cx.notify();
    }

    /// A5: edit-profile dialog overlay — name (`setName`), bio
    /// (`setBio`), username (`setUsername` + `checkChatUsername` +
    /// `reorderActiveUsernames` / `toggleUsernameIsActive`), and photo
    /// (`setProfilePhoto` / `deleteProfilePhoto`) sections with
    /// per-section saves. Centered over the shell like the add-contact
    /// dialog.
    pub(super) fn edit_profile_dialog_body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.dialogs.edit_profile_dialog.as_ref()?;
        if let Some(panel) = self.photo_sources_panel(cx) {
            return Some(panel);
        }
        let me = self.session().and_then(|s| s.my_user_id);
        let (active, disabled, editable) = me
            .and_then(|me| self.session().and_then(|s| s.user(me)))
            .map(|u| {
                (
                    u.active_usernames.clone(),
                    u.disabled_usernames.clone(),
                    u.editable_username.clone(),
                )
            })
            .unwrap_or_default();
        let has_photo = me
            .and_then(|me| self.session().and_then(|s| s.user_full_info(me)))
            .is_some_and(|info| info.photo_id.is_some());
        let username_text = dialog.username_text(cx);
        let verdict = self
            .session()
            .and_then(|s| s.users_state.username_check.verdict_for(&username_text));
        let checking = verdict.is_none()
            && self
                .session()
                .is_some_and(|s| s.users_state.username_check.is_checking(&username_text));
        let error = dialog.op.error().map(|reason| {
            qiro::lang::tr_with(keys::Q_PEOPLE_COULDNT_SAVE_REASON, &[("reason", reason)])
        });
        let bio_left = dialog
            .current_fields(cx)
            .bio_remaining(self.profile_bio_limit());
        let section_muted = cx.theme().muted_foreground;
        let section = move |title: &'static str| {
            div()
                .text_xs()
                .font_semibold()
                .text_color(section_muted)
                .child(title)
        };
        let verdict_line: AnyElement = if checking {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(tr(keys::Q_PEOPLE_CHECKING))
                .into_any_element()
        } else if verdict == Some(UsernameCheckResult::Purchasable) {
            // tdesktop `UsernameCheckInfo::PurchaseAvailable`: the Fragment
            // address from the app config, or its raw error without one.
            let url = self.session().and_then(|session| {
                session
                    .payments
                    .hub
                    .fragment
                    .username_url(username_text.trim_start_matches('@'))
            });
            match url {
                Some(url) => div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(super::fragment_link::text_with_link(
                        "edit-profile-username-fragment",
                        tr(keys::Q_PEOPLE_SORRY_THIS_LINK_IS_TAKEN),
                        tr(keys::Q_PEOPLE_LEARN_MORE),
                        "",
                        url,
                        cx.weak_entity(),
                        cx,
                    ))
                    .into_any_element(),
                None => div()
                    .text_sm()
                    .text_color(danger())
                    .child("INTERNAL_SERVER_ERROR")
                    .into_any_element(),
            }
        } else if let Some(result) = verdict {
            let (text, color) = match result {
                UsernameCheckResult::Available => (tr(keys::Q_PEOPLE_AVAILABLE), success()),
                UsernameCheckResult::Occupied => (tr(keys::Q_PEOPLE_OCCUPIED), danger()),
                UsernameCheckResult::Invalid => (tr(keys::Q_PEOPLE_INVALID_USERNAME), danger()),
                UsernameCheckResult::Purchasable => ("", danger()),
                UsernameCheckResult::PublicChatsTooMany => {
                    (tr(keys::Q_PEOPLE_TOO_MANY_PUBLIC_USERNAMES), danger())
                }
                UsernameCheckResult::PublicGroupsUnavailable => {
                    (tr(keys::Q_PEOPLE_UNAVAILABLE), danger())
                }
            };
            div()
                .text_sm()
                .text_color(color)
                .child(text)
                .into_any_element()
        } else {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(tr(keys::CREATE_CHANNEL_LINK_ABOUT))
                .into_any_element()
        };
        let mut usernames_body = rows::card(cx).p_1();
        for (i, (name, is_active)) in active
            .iter()
            .map(|name| (name, true))
            .chain(disabled.iter().map(|name| (name, false)))
            .enumerate()
        {
            usernames_body = usernames_body.child(self.profile_username_row(
                (i, active.len()),
                name,
                is_active,
                *name == editable,
                cx,
            ));
        }
        if let Some(focus) = dialog.focus {
            let error = error.or(match &dialog.save {
                qiro::state::Submit::Failed(reason) => Some(qiro::lang::tr_with(
                    keys::Q_PEOPLE_COULDNT_SAVE_REASON,
                    &[("reason", reason)],
                )),
                _ => None,
            });
            let body = match focus {
                ProfileField::Name => v_form()
                    .child(
                        field().label(tr(keys::Q_PEOPLE_FIRST_NAME)).child(
                            Textarea::new(&dialog.first_name_input)
                                .aria_label(tr(keys::Q_PEOPLE_FIRST_NAME)),
                        ),
                    )
                    .child(
                        field().label(tr(keys::Q_PEOPLE_LAST_NAME)).child(
                            Textarea::new(&dialog.last_name_input)
                                .aria_label(tr(keys::Q_PEOPLE_LAST_NAME)),
                        ),
                    )
                    .into_any_element(),
                ProfileField::Bio => div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Textarea::new(&dialog.bio_input).aria_label(tr(keys::INFO_BIO_LABEL)))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .text_xs()
                            .text_color(if bio_left < 0 {
                                Hsla::from(danger())
                            } else {
                                cx.theme().muted_foreground
                            })
                            .child(bio_left.to_string()),
                    )
                    .into_any_element(),
                ProfileField::Username => div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        Textarea::new(&dialog.username_input)
                            .aria_label(tr(keys::Q_PEOPLE_PUBLIC_USERNAME_2))
                            .h(px(40.)),
                    )
                    .child(verdict_line)
                    .child(usernames_body)
                    .into_any_element(),
                // The panel is gone: the box closes on the next frame.
                ProfileField::Photo => div().into_any_element(),
            };
            return Some(
                div()
                    .id("edit-profile-panel")
                    .flex()
                    .flex_col()
                    .gap_3()
                    .when_some(error, |this, error| {
                        this.child(div().text_sm().text_color(danger()).child(error))
                    })
                    .child(body)
                    .into_any_element(),
            );
        }
        // kit Phase 2 (redo): plain form content — the kit `Dialog`
        // provides the title, padding, and chrome via `.title()`.
        let mut panel = div().id("edit-profile-panel").flex().flex_col().gap_3();
        // The reason the last Save was refused, when no section operation
        // failed.
        let refused = match &dialog.save {
            qiro::state::Submit::Failed(reason) => Some(qiro::lang::tr_with(
                keys::Q_PEOPLE_COULDNT_SAVE_REASON,
                &[("reason", reason)],
            )),
            _ => None,
        };
        if let Some(error) = error.or(refused) {
            panel = panel.child(div().text_sm().text_color(danger()).child(error));
        }
        panel = panel
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(section(tr(keys::Q_PEOPLE_PHOTO)))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("edit-profile-set-photo")
                                    .label(tr(keys::PROFILE_SET_PHOTO_BUTTON))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.choose_photo_or_video(
                                            crate::ui::profile_photo_sources::PhotoTarget::Profile,
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .when(has_photo, |this| {
                                // No photo: nothing to remove (TGX shows no
                                // remove affordance either).
                                this.child(
                                    Button::new("edit-profile-remove-photo")
                                        .label(tr(keys::Q_PEOPLE_REMOVE_PHOTO))
                                        .secondary()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.remove_profile_photo(cx);
                                        })),
                                )
                            }),
                    )
                    .child(self.photo_source_buttons(cx)),
            )
            .child(
                v_form()
                    .child(
                        field().label(tr(keys::Q_PEOPLE_FIRST_NAME)).child(
                            Textarea::new(&dialog.first_name_input)
                                .aria_label(tr(keys::Q_PEOPLE_FIRST_NAME)),
                        ),
                    )
                    .child(
                        field().label(tr(keys::Q_PEOPLE_LAST_NAME)).child(
                            Textarea::new(&dialog.last_name_input)
                                .aria_label(tr(keys::Q_PEOPLE_LAST_NAME)),
                        ),
                    )
                    .child(
                        field().label(tr(keys::INFO_BIO_LABEL)).child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    Textarea::new(&dialog.bio_input)
                                        .aria_label(tr(keys::INFO_BIO_LABEL)),
                                )
                                .child(
                                    div()
                                        .id("edit-profile-bio-counter")
                                        .flex()
                                        .justify_end()
                                        .text_xs()
                                        .text_color(if bio_left < 0 {
                                            Hsla::from(danger())
                                        } else {
                                            cx.theme().muted_foreground
                                        })
                                        .child(bio_left.to_string()),
                                ),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(section(tr(keys::INFO_USERNAME_LABEL)))
                    .child(
                        Textarea::new(&dialog.username_input)
                            .aria_label(tr(keys::Q_PEOPLE_PUBLIC_USERNAME_2))
                            .h(px(40.)),
                    )
                    .child(verdict_line)
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("edit-profile-check-username")
                                    .label(tr(keys::Q_PEOPLE_CHECK))
                                    .secondary()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.check_profile_username(cx);
                                    })),
                            )
                            .child(
                                Button::new("edit-profile-save-username")
                                    .label(tr(keys::Q_PEOPLE_SET_USERNAME))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_profile_username(cx);
                                    })),
                            ),
                    )
                    .child(usernames_body),
            );
        // tdesktop's Settings phone row only explains that the number is
        // changed in the phone apps.
        let phone = me
            .and_then(|me| self.session().and_then(|s| s.user(me)))
            .map(|u| super::group_panels::format_phone(&u.phone_number))
            .unwrap_or_default();
        panel = panel.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(section(tr(keys::Q_PEOPLE_PHONE_NUMBER)))
                .child(div().text_sm().child(phone))
                .child(
                    div().flex().gap_2().child(
                        Button::new("edit-profile-change-phone")
                            .label(tr(keys::Q_PEOPLE_CHANGE_NUMBER))
                            .secondary()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_change_phone_dialog(cx);
                            })),
                    ),
                ),
        );
        // Name and profile colors live in their own box (tdesktop "Your
        // color"), which also covers the reply and profile icons.
        panel = panel.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(section(tr(keys::Q_PEOPLE_COLORS)))
                .child(
                    div().flex().gap_2().child(
                        Button::new("edit-profile-colors")
                            .label(tr(keys::Q_PEOPLE_NAME_AND_PROFILE_COLOR))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_peer_color_dialog(
                                    qiro::peer_color::PeerColorTab::Profile,
                                    cx,
                                );
                            })),
                    ),
                ),
        );
        Some(panel.into_any_element())
    }
}

crate::ui::shell::register_dialogs! {
    EditProfile => DialogSpec::new(
        6000,
        |app| app.dialogs.edit_profile_dialog.is_some(),
        QiroApp::build_edit_profile_dialog,
    )
    .close(|app, _, cx| app.close_edit_profile_dialog(cx)),
}
