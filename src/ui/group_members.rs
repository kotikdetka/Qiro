//! member-management dialog.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chrome::person_row::{PERSON_AVATAR, person_row, waiting_people};
use super::pressable::action_row;
use super::shell::DialogKind;
use super::shell::QiroShell;
use super::*;
use crate::ui::scroll_load::scrolled_near_end;
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::add_special::SpecialRole;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{ContactRow, MemberListFilter, SupergroupMembersFetch};
use qiro::telegram::envelope::{ChannelMemberStatus, ChatKind, MessageSender};

impl QiroApp {
    /// Slice G1: open the member-management dialog and kick off the
    /// member fetch for the current tab.
    pub(super) fn open_member_dialog(
        &mut self,
        chat_id: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_member_dialog_on(chat_id, MemberTab::All, window, cx);
    }

    /// Open the member dialog on `tab`, so its first ask is that tab's
    /// page and not the All tab's.
    pub(super) fn open_member_dialog_on(
        &mut self,
        chat_id: ChatId,
        tab: MemberTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_basic_group = self.session().is_some_and(|session| {
            session
                .chats
                .get(&chat_id.0)
                .is_some_and(|chat| matches!(chat.kind, ChatKind::BasicGroup { .. }))
        });
        let mut dialog = MemberDialog::new(window, cx, chat_id, is_basic_group);
        dialog.tab = tab;
        self.admin.member_dialog = Some(dialog);
        self.open_box(DialogKind::Member);
        // Slice G1: a fresh dialog open clears the last action error —
        // stale failures from a previous open must not linger.
        if let Some(live) = self.live.as_mut() {
            live.driver.session.groups.open_member_actions(chat_id.0);
        } else if let Some(session) = self.demo_session.as_mut() {
            session.groups.open_member_actions(chat_id.0);
        }
        cx.notify();
        self.refresh_member_dialog(cx);
    }

    pub(super) fn close_member_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(dialog) = self.admin.member_dialog.take() {
            let chat_id = dialog.chat_id;
            if let Some(live) = self.live.as_mut() {
                live.driver
                    .session
                    .groups
                    .clear_add_members_failed(chat_id.0);
            } else if let Some(session) = self.demo_session.as_mut() {
                session.groups.clear_add_members_failed(chat_id.0);
            }
        }
        cx.notify();
    }

    /// Slice G1: (re)fetch the member page the dialog's current tab
    /// shows. Basic groups read `getBasicGroupFullInfo`; supergroups
    /// read the matching `getSupergroupMembers` filter.
    pub(super) fn refresh_member_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.admin.member_dialog.as_ref() else {
            return;
        };
        let query = dialog.search_input.read(cx).value().trim().to_string();
        self.refresh_member_dialog_list(query, cx);
    }

    /// Ask again for the list the dialog shows (its `searched` query), not
    /// for the text typed since: the poll uses this for a `Stale` list.
    pub(super) fn refresh_shown_member_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.admin.member_dialog.as_ref() else {
            return;
        };
        let query = dialog.searched.clone();
        self.refresh_member_dialog_list(query, cx);
    }

    fn refresh_member_dialog_list(&mut self, query: String, cx: &mut Context<Self>) {
        let Some(dialog) = self.admin.member_dialog.as_ref() else {
            return;
        };
        let (chat_id, is_basic_group, tab) = (dialog.chat_id, dialog.is_basic_group, dialog.tab);
        let Some(live) = self.live.as_mut() else {
            if let Some(dialog) = self.admin.member_dialog.as_mut() {
                dialog.searched = query;
            }
            return;
        };
        let result = if is_basic_group {
            live.driver.fetch_basic_group_members(chat_id).map(|_| ())
        } else if tab == MemberTab::All && !query.is_empty() {
            live.driver
                .refresh_supergroup_members(chat_id, MemberListFilter::Search, &query)
                .map(|_| ())
        } else {
            let can_restrict = live.driver.session.chat_can_restrict_members(chat_id);
            let filter = tab
                .filter()
                .unwrap_or(MemberListFilter::Recent)
                .shown_for(can_restrict);
            live.driver
                .refresh_supergroup_members(chat_id, filter, &query)
                .map(|_| ())
        };
        // The list follows the query once it was asked for; a send that
        // failed leaves the last asked query's list on screen.
        match result {
            Ok(()) => {
                if let Some(dialog) = self.admin.member_dialog.as_mut() {
                    dialog.searched = query;
                }
            }
            Err(_) => self.set_note(StatusNote::error(tr(keys::Q_PEOPLE_COULD_NOT_LOAD_MEMBERS))),
        }
        cx.notify();
    }

    pub(super) fn member_dialog_tab(&mut self, tab: MemberTab, cx: &mut Context<Self>) {
        if let Some(dialog) = self.admin.member_dialog.as_mut() {
            dialog.tab = tab;
        }
        self.refresh_member_dialog(cx);
    }

    pub(super) fn toggle_member_add_user(&mut self, user_id: i64, cx: &mut Context<Self>) {
        if let Some(dialog) = self.admin.member_dialog.as_mut() {
            if let Some(position) = dialog.add_selected.iter().position(|id| *id == user_id) {
                dialog.add_selected.remove(position);
            } else {
                dialog.add_selected.push(user_id);
            }
            cx.notify();
        }
    }

    /// Slice G1: add the picked contacts (`addChatMember` per user for
    /// basic groups, one bulk `addChatMembers` for supergroups — the
    /// driver picks). Failures surface via `FailedToAddMembers` in
    /// `status_note` through the session's `add_members_failed` map.
    pub(super) fn submit_member_add(&mut self, cx: &mut Context<Self>) {
        let (chat_id, user_ids) = match self.admin.member_dialog.as_mut() {
            Some(dialog) => (dialog.chat_id, std::mem::take(&mut dialog.add_selected)),
            None => return,
        };
        if user_ids.is_empty() {
            self.set_note(StatusNote::silent(tr(
                keys::Q_PEOPLE_PICK_AT_LEAST_ONE_CONTACT,
            )));
            cx.notify();
            return;
        }
        let (note, sent) = match self.live.as_mut() {
            Some(live) => match live.driver.add_chat_members(chat_id, &user_ids) {
                Ok(_) => (StatusNote::silent(tr(keys::Q_PEOPLE_ADDING_MEMBERS)), true),
                Err(_) => (
                    StatusNote::error(tr(keys::Q_PEOPLE_COULD_NOT_ADD_MEMBERS)),
                    false,
                ),
            },
            None => (
                StatusNote::info(tr(keys::Q_PEOPLE_ADDING_MEMBERS_NEEDS_A_LIVE)),
                false,
            ),
        };
        // An add that did not go out keeps the picked contacts to try again.
        if !sent && let Some(dialog) = self.admin.member_dialog.as_mut() {
            dialog.add_selected = user_ids;
        }
        self.set_note(note);
        // TDLib sends `updateChatMember` to bots only: the add's own answer
        // (`failedToAddMembers`) drops the cached pages and marks the chat
        // stale, and `poll_live` refetches the open dialog's page then.
        self.refresh_member_dialog(cx);
    }

    /// kit Phase 2 (redo): member dialog hosted in a kit `Dialog` via
    /// `window.open_dialog`. Esc / backdrop / ✕ clear state via `on_close`.
    pub(super) fn build_member_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close = QiroShell::on_close_kind(app, shell, DialogKind::Member, |this, _, cx| {
            this.close_member_dialog(cx);
        });
        app.update(cx, |this, cx| {
            let dialog = dialog.overlay(true);
            let Some(dialog_state) = this.admin.member_dialog.as_ref() else {
                return dialog
                    .title(crate::ui::shell::dialog_title(tr(
                        keys::Q_PEOPLE_MANAGE_MEMBERS,
                    )))
                    .on_close(on_close);
            };
            let chat_id = dialog_state.chat_id;
            let is_basic_group = dialog_state.is_basic_group;
            let tab = dialog_state.tab;
            let add_open = dialog_state.add_open;
            let add_query = dialog_state.add_search.read(cx).value();
            let add_selected = dialog_state.add_selected.clone();
            let can_restrict = this
                .session()
                .is_some_and(|session| session.chat_can_restrict_members(chat_id));
            let can_add = this
                .session()
                .is_some_and(|session| session.chat_can_add_members(chat_id));
            let fetch = this.member_dialog_fetch();

            let mut body = div().flex().flex_col().gap_2();
            // kit Phase 3: the member tab strip as a kit segmented
            // `TabBar` — the visible tabs depend on group type and the
            // viewer's restrict permission, as before.
            let visible_tabs: Vec<MemberTab> = [
                MemberTab::All,
                MemberTab::Administrators,
                MemberTab::Restricted,
                MemberTab::Banned,
            ]
            .into_iter()
            .filter(|member_tab| {
                if is_basic_group && *member_tab != MemberTab::All {
                    return false;
                }
                if !can_restrict && matches!(member_tab, MemberTab::Restricted | MemberTab::Banned)
                {
                    return false;
                }
                true
            })
            .collect();
            let selected_tab = visible_tabs.iter().position(|t| *t == tab).unwrap_or(0);
            let member_weak = cx.weak_entity();
            let mut member_bar = TabBar::new("g1-member-tabs").segmented();
            for member_tab in &visible_tabs {
                member_bar = member_bar.child(Tab::new().label(member_tab.label()));
            }
            body = body.child(member_bar.selected_index(selected_tab).on_click(
                move |ix, window, cx| {
                    if let Some(member_tab) = visible_tabs.get(*ix).copied() {
                        let _ = member_weak.update(cx, |this, cx| {
                            this.member_dialog_tab(member_tab, cx);
                            this.close_kit_dialog_if_done(DialogKind::Member, window, cx);
                        });
                    }
                },
            ));
            if let Some(error) = this
                .session()
                .and_then(|session| session.groups.member_action_error(chat_id.0))
                .map(str::to_owned)
            {
                body = body.child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .p_2()
                        .rounded(px(16.))
                        .bg(danger_bg_deep())
                        .child(div().text_sm().text_color(danger_pale()).child(error))
                        .child(
                            Button::new("g1-member-action-error-dismiss")
                                .label(tr(keys::GROUP_REQUESTS_DISMISS))
                                .ghost()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.dismiss_member_action_error(chat_id, cx);
                                    this.close_kit_dialog_if_done(DialogKind::Member, window, cx);
                                })),
                        ),
                );
            }
            // Search (supergroups only — basic groups list everyone).
            if !is_basic_group {
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div().flex_1().child(
                                Textarea::new(&dialog_state.search_input)
                                    .aria_label(tr(keys::Q_PEOPLE_SEARCH_MEMBERS))
                                    .h(px(40.)),
                            ),
                        )
                        .child(
                            Button::new("g1-member-search")
                                .icon(IconName::Search)
                                .custom(super::composer_ui::still_icon_button(cx))
                                .rounded_full()
                                .size(px(40.))
                                .accessibility_label(tr(keys::Q_PEOPLE_SEARCH))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.refresh_member_dialog(cx);
                                    this.close_kit_dialog_if_done(DialogKind::Member, window, cx);
                                })),
                        ),
                );
            }
            // Member rows.
            let add_special = match tab {
                MemberTab::Restricted if can_restrict => Some((
                    SpecialRole::Restricted,
                    IconName::UserPlus,
                    tr(keys::CHANNEL_ADD_EXCEPTION),
                )),
                MemberTab::Banned if can_restrict => Some((
                    SpecialRole::Kicked,
                    IconName::UserX,
                    tr(keys::CHANNEL_ADD_REMOVED),
                )),
                _ => None,
            };
            if let Some((role, icon, label)) = add_special {
                body = body.child(
                    action_row("g1-member-add-special", Some(icon), label, false, cx).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.open_add_special(chat_id, role, window, cx);
                        }),
                    ),
                );
            }
            let mut list = div()
                .id("g1-member-list")
                .flex()
                .flex_col()
                .max_h(px(320.))
                .overflow_y_scroll()
                .track_scroll(&dialog_state.scroll)
                .on_scroll(cx.listener(|this, _, _, _| this.member_dialog_load_more()));
            match fetch {
                None
                | Some(
                    SupergroupMembersFetch::Loading { .. } | SupergroupMembersFetch::Stale { .. },
                ) => {
                    list = list.children(waiting_people(4));
                }
                Some(
                    SupergroupMembersFetch::Failed(message)
                    | SupergroupMembersFetch::NotSent(message),
                ) => {
                    list = list.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(message),
                            )
                            .child(
                                Button::new("g1-member-retry")
                                    .label(tr(keys::Q_PEOPLE_RETRY))
                                    .secondary()
                                    .small()
                                    .rounded_full()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.refresh_member_dialog(cx);
                                        this.close_kit_dialog_if_done(
                                            DialogKind::Member,
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    );
                }
                Some(SupergroupMembersFetch::Loaded { members, .. }) => {
                    if members.is_empty() {
                        list = list.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(tr(keys::Q_PEOPLE_NO_MEMBERS)),
                        );
                    }
                    for member in members.iter() {
                        list = list.child(this.member_row(chat_id, member, cx));
                    }
                }
            }
            body = body.child(list);
            // Add-members section.
            if can_add && tab == MemberTab::All {
                let toggle_label = if add_open {
                    tr(keys::Q_PEOPLE_ADD_MEMBERS)
                } else {
                    tr(keys::CHANNEL_ADD_MEMBERS)
                };
                body = body.child(
                    action_row(
                        "g1-add-toggle",
                        Some(IconName::UserPlus),
                        toggle_label,
                        false,
                        cx,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Some(dialog) = this.admin.member_dialog.as_mut() {
                            dialog.add_open.toggle();
                            cx.notify();
                        }
                        this.close_kit_dialog_if_done(DialogKind::Member, window, cx);
                    })),
                );
                if add_open {
                    if let Some(failed) = this
                        .session()
                        .map(|session| session.groups.add_members_failed(chat_id.0))
                        .filter(|count| *count > 0)
                    {
                        body = body.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().text_xs().text_color(danger()).child(
                                    tr_with(
                                        keys::Q_PEOPLE_MEMBER_S_COULD_NOT_BE,
                                        &[("failed", &failed.to_string())],
                                    ),
                                ))
                                .child(
                                    Button::new("g1-add-failed-dismiss")
                                        .label(tr(keys::GROUP_REQUESTS_DISMISS))
                                        .ghost()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            if let Some(live) = this.live.as_mut() {
                                                live.driver
                                                    .session
                                                    .groups
                                                    .clear_add_members_failed(chat_id.0);
                                            }
                                            cx.notify();
                                            this.close_kit_dialog_if_done(
                                                DialogKind::Member,
                                                window,
                                                cx,
                                            );
                                        })),
                                ),
                        );
                    }
                    body = body.child(
                        div().flex_1().child(
                            Textarea::new(&dialog_state.add_search)
                                .aria_label(tr(keys::Q_PEOPLE_SEARCH_PEOPLE_TO_ADD))
                                .h(px(40.)),
                        ),
                    );
                    let mut add_list = div()
                        .id("g1-add-contacts")
                        .flex()
                        .flex_col()
                        .gap_1()
                        .max_h(px(160.))
                        .overflow_y_scroll();
                    let rows = this.g1_contact_rows(&add_query, cx);
                    for row in rows.iter().take(50) {
                        let is_selected = add_selected.contains(&row.user_id);
                        add_list = add_list.child(this.g1_contact_checkbox(
                            "g1-add".to_string(),
                            row,
                            is_selected,
                            row.user_id,
                            cx,
                        ));
                    }
                    body = body.child(add_list);
                    body = body.child(
                        Button::new("g1-add-submit")
                            .primary()
                            .rounded_full()
                            .h(px(44.))
                            .label(if add_selected.is_empty() {
                                tr(keys::CHANNEL_ADD_MEMBERS).to_string()
                            } else {
                                tr_with(
                                    keys::Q_PEOPLE_ADD_MEMBER_S,
                                    &[("len", &(add_selected.len()).to_string())],
                                )
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.submit_member_add(cx);
                                this.close_kit_dialog_if_done(DialogKind::Member, window, cx);
                            })),
                    );
                }
            }
            let body = body.into_any_element();
            dialog
                .title(crate::ui::shell::dialog_title(if is_basic_group {
                    tr(keys::SELECT_NEXT_OWNER_BOX_SUB_MEMBERS_GROUP)
                } else {
                    tr(keys::Q_PEOPLE_MANAGE_MEMBERS)
                }))
                .content(crate::ui::shell::one_shot_dialog_content(
                    body.into_any_element(),
                ))
                .on_close(on_close)
        })
    }

    /// Slice G1: contact rows filtered by a dialog search query.
    pub(super) fn g1_contact_rows(&self, query: &str, _cx: &mut Context<Self>) -> Vec<ContactRow> {
        let query = query.trim().to_lowercase();
        self.session()
            .map(|session| {
                session
                    .contact_rows()
                    .into_iter()
                    .filter(|row| query.is_empty() || row.name.to_lowercase().contains(&query))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Slice G1: one contact row with a checkbox, shared by the
    /// create-chat and add-members pickers.
    pub(super) fn g1_contact_checkbox(
        &self,
        id_prefix: String,
        row: &ContactRow,
        selected: bool,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = row.name.clone();
        let status = row.status_text.clone();
        let online = row.is_online;
        let photo = self
            .session()
            .and_then(|s| s.user_photo_path(user_id))
            .map(std::path::PathBuf::from);
        let theme = cx.theme().clone();
        // DESIGN.md: a person in a picker is a list row like the chat list:
        // avatar 40, name 14 over a 13 status line, hover pill 16.
        div()
            .id(format!("{id_prefix}-contact-{user_id}"))
            .w_full()
            .px_2()
            .py_1p5()
            .rounded(px(16.))
            .hover(|row| row.bg(theme.secondary))
            .child(
                // The staged picks flip, so fire only when the requested
                // value differs from the rendered one.
                Checkbox::new(format!("{id_prefix}-toggle-{user_id}"))
                    .checked(selected)
                    .w_full()
                    .items_center()
                    .accessibility_label(name.clone())
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_3()
                            .items_center()
                            .child(super::message_text::kit_avatar_element(
                                &name,
                                photo.as_deref(),
                                px(PERSON_AVATAR),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(14.))
                                            .font_medium()
                                            .truncate()
                                            .child(name),
                                    )
                                    .when(!status.is_empty(), |col| {
                                        col.child(
                                            div()
                                                .text_size(px(13.))
                                                .truncate()
                                                .text_color(if online {
                                                    theme.primary
                                                } else {
                                                    theme.muted_foreground
                                                })
                                                .child(status),
                                        )
                                    }),
                            ),
                    )
                    .on_click(cx.listener(move |this, &on, _, cx| {
                        if on != selected {
                            this.toggle_g1_contact_pick(&id_prefix, user_id, cx);
                        }
                    })),
            )
            .into_any_element()
    }

    /// Slice G1: route a contact checkbox toggle to the open dialog
    /// that owns `id_prefix`.
    pub(super) fn toggle_g1_contact_pick(
        &mut self,
        id_prefix: &str,
        user_id: i64,
        cx: &mut Context<Self>,
    ) {
        match id_prefix {
            "g1-create" => self.toggle_new_chat_user(user_id, cx),
            "g1-add" => self.toggle_member_add_user(user_id, cx),
            // Phase 9.3: the story composer's "Selected users" picker.
            "story-composer" => self.toggle_story_composer_user(user_id, cx),
            // Phase 9.5: the viewer privacy editor's "Selected users" picker.
            "story-privacy" => self.toggle_story_privacy_user(user_id, cx),
            // B14: the story viewer's close-friends editor.
            "story-close-friends" => self.toggle_close_friend(user_id, cx),
            _ => {}
        }
    }

    /// Slice G1: the member page the dialog's current tab shows.
    pub(super) fn member_dialog_fetch(&self) -> Option<SupergroupMembersFetch> {
        let dialog = self.admin.member_dialog.as_ref()?;
        let session = self.session()?;
        if dialog.is_basic_group {
            return session
                .groups
                .basic_group_members
                .get(&dialog.chat_id.0)
                .cloned();
        }
        let filter = self.member_dialog_filter()?;
        session
            .groups
            .member_fetch((dialog.chat_id.0, filter))
            .cloned()
    }

    /// Whether the page the dialog's current tab shows is `Stale` (a
    /// membership change made it out of date and nobody asked again yet).
    pub(super) fn member_dialog_is_stale(&self) -> bool {
        let (Some(dialog), Some(session)) = (self.admin.member_dialog.as_ref(), self.session())
        else {
            return false;
        };
        if dialog.is_basic_group {
            return session.groups.basic_members_are_stale(dialog.chat_id.0);
        }
        self.member_dialog_filter().is_some_and(|filter| {
            session
                .groups
                .member_list_is_stale((dialog.chat_id.0, filter))
        })
    }

    /// The supergroup list the dialog's tab and search show.
    fn member_dialog_filter(&self) -> Option<MemberListFilter> {
        let dialog = self.admin.member_dialog.as_ref()?;
        let session = self.session()?;
        let query = dialog.searched.as_str();
        let filter = match dialog.tab.filter() {
            Some(filter) => filter,
            None if query.trim().is_empty() => MemberListFilter::Recent,
            None => MemberListFilter::Search,
        };
        Some(filter.shown_for(session.chat_can_restrict_members(dialog.chat_id)))
    }

    /// The member dialog scrolled: near the end of the list, ask for the
    /// next page (tdesktop pages `getSupergroupMembers` past the first).
    fn member_dialog_load_more(&mut self) {
        let Some(dialog) = self.admin.member_dialog.as_ref() else {
            return;
        };
        if dialog.is_basic_group {
            return;
        }
        let Some(filter) = self.member_dialog_filter() else {
            return;
        };
        let (chat_id, scroll) = (dialog.chat_id, dialog.scroll.clone());
        let query = dialog.searched.clone();
        self.load_more_members(chat_id, filter, &query, &scroll);
    }

    /// Ask for the next page of a member list once `scroll` is near its
    /// end and the server has more.
    pub(super) fn load_more_members(
        &mut self,
        chat_id: ChatId,
        filter: MemberListFilter,
        query: &str,
        scroll: &ScrollHandle,
    ) {
        if !scrolled_near_end(scroll) {
            return;
        }
        let loaded = self.session().and_then(|session| {
            match session.groups.member_fetch((chat_id.0, filter)) {
                Some(SupergroupMembersFetch::Loaded {
                    members,
                    total_count,
                }) => Some((members.len() as i32, *total_count)),
                _ => None,
            }
        });
        let Some(loaded) = loaded
            .filter(|(loaded, total)| loaded < total)
            .map(|(loaded, _)| loaded)
        else {
            return;
        };
        if let Some(live) = self.live.as_mut() {
            let _ = live
                .driver
                .fetch_supergroup_members_more(chat_id, filter, query, loaded);
        }
    }

    pub(super) fn member_status_label(status: ChannelMemberStatus) -> &'static str {
        match status {
            ChannelMemberStatus::Creator => tr(keys::Q_PEOPLE_STATUS_OWNER),
            ChannelMemberStatus::Administrator => tr(keys::ADMIN_BADGE),
            ChannelMemberStatus::Member => tr(keys::Q_PEOPLE_STATUS_MEMBER),
            ChannelMemberStatus::Restricted => tr(keys::Q_PEOPLE_STATUS_RESTRICTED),
            ChannelMemberStatus::Banned => tr(keys::Q_PEOPLE_STATUS_BANNED),
            ChannelMemberStatus::Left => tr(keys::Q_PEOPLE_STATUS_LEFT),
            ChannelMemberStatus::Unknown => "",
        }
    }

    /// Slice G1: one member row — name, status, and the tab's actions
    /// (restrict/ban on All, edit/unrestrict on Restricted, unban on
    /// Banned; admins are read-only here — promotion lives in the
    /// admin dialog). Actions only render for user senders and when
    /// the viewer may restrict members.
    pub(super) fn member_row(
        &self,
        chat_id: ChatId,
        member: &qiro::telegram::envelope::ParsedChatMember,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let user_id = match member.member_id {
            MessageSender::User { user_id } => Some(user_id),
            MessageSender::Chat { .. } => None,
        };
        let name = user_id
            .and_then(|id| {
                self.session()
                    .and_then(|session| session.user(id))
                    .map(|user| user.display_name())
            })
            .unwrap_or_else(|| match member.member_id {
                MessageSender::User { user_id } => {
                    tr_with(keys::Q_PEOPLE_USER, &[("user_id", &user_id.to_string())])
                }
                MessageSender::Chat { chat_id } => tr_with(
                    keys::Q_PEOPLE_CHANNEL_2,
                    &[("chat_id", &chat_id.to_string())],
                ),
            });
        let tab = self.admin.member_dialog.as_ref().map(|dialog| dialog.tab);
        let set_by = self.member_set_by(member);
        let status_label = match (tab, set_by, member.restriction()) {
            (Some(MemberTab::Restricted), Some(by), _) => {
                tr_with(keys::CHANNEL_BANNED_STATUS_RESTRICTED_BY, &[("user", &by)])
            }
            (Some(MemberTab::Banned), Some(by), _) => {
                tr_with(keys::CHANNEL_BANNED_STATUS_REMOVED_BY, &[("user", &by)])
            }
            (_, _, Some(restriction)) => {
                super::restricted_exceptions::restricted_row_status(restriction)
            }
            _ => Self::member_status_label(member.status()).to_string(),
        };
        let avatar = match member.member_id {
            MessageSender::User { user_id } => self.user_avatar(user_id, &name, PERSON_AVATAR),
            MessageSender::Chat { chat_id } => {
                self.community_chat_avatar(chat_id, &name, PERSON_AVATAR)
            }
        };
        // The admin's custom title (`chatMember.tag`) ends the row, as
        // tdesktop's rank does.
        let row = person_row(
            format!("g1-member-row-{}", user_id.unwrap_or_default()),
            avatar,
            name,
            status_label,
            cx,
        )
        .when(!member.tag.is_empty(), |row| {
            row.child(
                div()
                    .flex_none()
                    .max_w(px(120.))
                    .truncate()
                    .text_size(px(13.))
                    .text_color(cx.theme().primary)
                    .child(member.tag.clone()),
            )
        });
        // The member menu (tdesktop `rowContextMenu`): right-click the row
        // or use the "more" button. Which items appear is decided by
        // `qiro::moderation::member_menu_actions` from the viewer's rights.
        let build = self.member_menu_build(chat_id, member, cx);
        match build {
            Some(build) => {
                let for_button = build.clone();
                row.child(
                    Button::new(format!("g1-member-more-{}", user_id.unwrap_or_default()))
                        .icon(IconName::EllipsisVertical)
                        .custom(super::composer_ui::still_icon_button(cx))
                        .rounded_full()
                        .small()
                        .accessibility_label(tr(keys::Q_PEOPLE_MEMBER_ACTIONS))
                        .dropdown_menu(move |menu, window, cx| for_button(menu, window, cx)),
                )
                .context_menu(move |menu, window, cx| build(menu, window, cx))
                .into_any_element()
            }
            None => row.into_any_element(),
        }
    }
}

crate::ui::shell::register_dialogs! {
    Member => DialogSpec::new(
        4300,
        |app| app.admin.member_dialog.is_some(),
        QiroApp::build_member_dialog,
    )
    .close(|app, _, cx| app.close_member_dialog(cx)),
}
