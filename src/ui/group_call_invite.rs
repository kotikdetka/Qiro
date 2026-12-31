//! The invite box over a group call's window (tdesktop `PrepareInviteBox`):
//! a search field, the group's members, then your contacts who aren't in
//! the group (the server's people too while you search), each picked by a
//! click; one button invites them all. Picking someone outside the group
//! asks first whether to add them to it. A conference call has no group:
//! its box starts with the call's link and lists the contacts alone. What
//! the box lists is `Session::call_invite_view`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chrome::person_row::{PERSON_AVATAR, Pick, pick_row};
use super::group_call_state::CallBox;
use super::group_call_ui::call_box;
use crate::ui::status_note::StatusNote;
use gpui_base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{
    ActiveTheme, Sizable, StyledExt, VirtualListScrollHandle, WindowExt, v_virtual_list,
};
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with, trn_with};
use qiro::state::{
    ActiveGroupCall, AddPeopleEmpty, AddPeopleRow, CallInvitePicks, CallInviteView, ContactsView,
    MemberListFilter,
};
use qiro::telegram::envelope::{ChatKind, MessageSender};
use std::rc::Rc;

const HEADING: f32 = 28.;
const ROW: f32 = 56.;
const FIELD: f32 = 40.;
/// The list keeps its height while a search narrows it.
const LIST: f32 = 300.;

/// The open box.
pub(crate) struct InviteBox {
    picks: CallInvitePicks,
    field: SearchField,
    step: InviteStep,
    scroll: VirtualListScrollHandle,
}

/// The search field is made in the call window, when the box first shows
/// there.
enum SearchField {
    Unbuilt,
    Open(Entity<TextareaState>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InviteStep {
    Picking,
    /// Some of the picked aren't in the group: add them to it?
    ConfirmAdd,
}

impl InviteBox {
    pub(crate) fn new() -> Self {
        Self {
            picks: CallInvitePicks::default(),
            field: SearchField::Unbuilt,
            step: InviteStep::Picking,
            scroll: VirtualListScrollHandle::new(),
        }
    }
}

/// One line of the list.
enum Line {
    Heading(&'static str),
    Person { row: AddPeopleRow, member: bool },
}

fn lines(view: CallInviteView, sections: bool) -> Vec<Line> {
    let people = view.people.rows.into_iter().chain(view.people.global);
    let mut lines = Vec::new();
    let mut section = |heading: &'static str, rows: Vec<AddPeopleRow>, member: bool| {
        if rows.is_empty() {
            return;
        }
        if sections {
            lines.push(Line::Heading(heading));
        }
        lines.extend(rows.into_iter().map(|row| Line::Person { row, member }));
    };
    section(tr(keys::GROUP_CALL_INVITE_MEMBERS), view.members, true);
    section(
        tr(if view.people.searching {
            keys::GROUP_CALL_INVITE_SEARCH_RESULTS
        } else {
            keys::CONTACTS_HEADER
        }),
        people.collect(),
        false,
    );
    lines
}

impl QiroApp {
    /// Open the invite box; the people it lists are asked for.
    pub(super) fn open_group_call_invite(&mut self, cx: &mut Context<Self>) {
        // Without a tracked call there is nothing to invite to.
        if self.group_call_needs_unlock(cx)
            || !self.open_call_box(CallBox::Invite(InviteBox::new()))
        {
            return;
        }
        self.fetch_group_call_invite_people();
        cx.notify();
    }

    fn group_call_invite_chat(&self) -> Option<ChatId> {
        let call = self.session()?.calls.active_group_call.as_ref()?;
        self.group_call_chat(call).map(|chat| chat.id)
    }

    /// The members and the contacts not asked for yet (or refused).
    fn fetch_group_call_invite_people(&mut self) {
        let chat = self.group_call_invite_chat();
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if live.driver.session.users_state.contacts.data().is_none() {
            let _ = live.driver.fetch_contacts();
        }
        if let Some(chat) = chat {
            // Each asks only for its own kind of group; a refusal is drawn
            // as a list without members, the contacts stay usable.
            let _ = live
                .driver
                .fetch_supergroup_members(chat, MemberListFilter::Recent, "");
            if matches!(
                live.driver.session.chats.get(&chat.0),
                Some(chat) if matches!(chat.kind, ChatKind::BasicGroup { .. })
            ) {
                let _ = live.driver.fetch_basic_group_members(chat);
            }
        }
    }

    pub(super) fn invite_box(&self) -> Option<&InviteBox> {
        match self.call_box() {
            Some(CallBox::Invite(open)) => Some(open),
            _ => None,
        }
    }

    fn invite_box_mut(&mut self) -> Option<&mut InviteBox> {
        match self.call_view_mut().map(|view| &mut view.open) {
            Some(CallBox::Invite(open)) => Some(open),
            _ => None,
        }
    }

    /// The box closes, whichever way, and its search with it.
    pub(super) fn close_group_call_invite(&mut self, cx: &mut Context<Self>) {
        self.close_call_box();
        self.close_conference_link();
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.search_add_people("");
        }
        cx.notify();
    }

    fn search_group_call_invite(&mut self, query: &str, cx: &mut Context<Self>) {
        let chat = self.group_call_invite_chat();
        if let Some(open) = self.invite_box() {
            open.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        if let Some(live) = self.live.as_mut() {
            let query = query.trim();
            let _ = live.driver.search_add_people(query);
            if let Some(chat) = chat.filter(|_| !query.is_empty()) {
                let _ =
                    live.driver
                        .refresh_supergroup_members(chat, MemberListFilter::Search, query);
            }
        }
        cx.notify();
    }

    fn group_call_invite_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<TextareaState>> {
        if let SearchField::Open(input) = &self.invite_box()?.field {
            return Some(input.clone());
        }
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 1)
                .submit_on_enter(false)
                .placeholder(tr(keys::PARTICIPANT_FILTER))
        });
        cx.subscribe_in(
            &input,
            window,
            |this, state, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    let query = state.read(cx).value().to_string();
                    this.search_group_call_invite(&query, cx);
                }
                InputEvent::PressEnter { .. } => {
                    let first = this
                        .group_call_invite_view(cx)
                        .and_then(|view| view.first_pickable());
                    if let Some((user_id, member)) = first {
                        this.toggle_group_call_invite(user_id, member, cx);
                    }
                }
                _ => {}
            },
        )
        .detach();
        input.update(cx, |input, cx| input.focus(window, cx));
        self.invite_box_mut()?.field = SearchField::Open(input.clone());
        Some(input)
    }

    fn group_call_invite_view(&self, cx: &App) -> Option<CallInviteView> {
        let open = self.invite_box()?;
        let session = self.session()?;
        let call = session.calls.active_group_call.as_ref()?;
        let query = match &open.field {
            SearchField::Open(input) => input.read(cx).value().to_string(),
            SearchField::Unbuilt => String::new(),
        };
        let in_call: Vec<i64> = call
            .participants
            .iter()
            .filter_map(|participant| match participant.participant_id {
                MessageSender::User { user_id } => Some(user_id),
                MessageSender::Chat { .. } => None,
            })
            .collect();
        let chat = self.group_call_chat(call).map(|chat| chat.id);
        Some(session.call_invite_view(chat, &in_call, &open.picks, &query))
    }

    fn toggle_group_call_invite(&mut self, user_id: i64, member: bool, cx: &mut Context<Self>) {
        if let Some(open) = self.invite_box_mut() {
            open.picks.toggle(user_id, member);
        }
        cx.notify();
    }

    /// "Invite": whoever isn't in the group is asked about first.
    fn submit_group_call_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let has_group = self.group_call_invite_chat().is_some();
        if let Some(open) = self.invite_box_mut()
            && has_group
            && !open.picks.others.is_empty()
        {
            open.step = InviteStep::ConfirmAdd;
            cx.notify();
            return;
        }
        self.send_group_call_invite(window, cx);
    }

    fn send_group_call_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chat = self.group_call_invite_chat();
        let Some(picks) = self
            .invite_box()
            .map(|open| open.picks.clone())
            .filter(|picks| !picks.is_empty())
        else {
            return;
        };
        match self.live.as_mut() {
            Some(live) => match live.driver.invite_to_group_call(chat, &picks) {
                // Those who join the group first are invited after it.
                Ok(()) if chat.is_some() && !picks.others.is_empty() => {}
                Ok(()) => {
                    let text = self.group_call_invited_text(&picks.all(), chat.is_none());
                    window.push_notification(Notification::new().message(text), cx);
                }
                // The box stays, with everyone still picked.
                Err(_) => {
                    let text = tr(keys::Q_AV_COULDNT_INVITE_TO_THE_VOICE);
                    window.push_notification(Notification::new().message(text), cx);
                    return;
                }
            },
            None => self.set_note(StatusNote::info(tr(
                keys::Q_AV_INVITES_NEED_A_LIVE_CONNECTION,
            ))),
        }
        self.close_group_call_invite(cx);
    }

    /// Who was invited, by name when it is one person.
    fn group_call_invited_text(&self, users: &[i64], conference: bool) -> String {
        let (one, many) = if conference {
            (
                keys::CONFCALL_INVITE_DONE_USER,
                keys::CONFCALL_INVITE_DONE_MANY,
            )
        } else {
            (
                keys::GROUP_CALL_INVITE_DONE_USER,
                keys::GROUP_CALL_INVITE_DONE_MANY,
            )
        };
        match users {
            [user_id] => tr_with(one, &[("user", &self.first_name_of(*user_id))]),
            _ => trn_with(many, users.len(), &[]),
        }
        .replace("**", "")
    }

    fn first_name_of(&self, user_id: i64) -> String {
        self.session()
            .and_then(|session| session.user(user_id))
            .map(|user| user.display_name())
            .unwrap_or_default()
    }

    fn group_call_invite_line(&self, line: &Line, cx: &mut Context<Self>) -> AnyElement {
        match line {
            Line::Heading(text) => div()
                .h(px(HEADING))
                .flex()
                .items_center()
                .px_2()
                .text_size(px(13.))
                .font_semibold()
                .text_color(cx.theme().muted_foreground)
                .child(*text)
                .into_any_element(),
            Line::Person { row, member } => {
                let (user_id, member) = (row.user_id, *member);
                pick_row(
                    ("group-call-invite-person", user_id as u64),
                    user_id as u64,
                    self.user_avatar(user_id, &row.name, PERSON_AVATAR),
                    Pick {
                        name: row.name.clone().into(),
                        status: row.status.clone().into(),
                        online: false,
                        ticked: row.checked,
                        disabled: row.already_in,
                    },
                    cx.listener(move |this, _: &bool, _, cx| {
                        this.toggle_group_call_invite(user_id, member, cx);
                    }),
                    cx,
                )
                .debug_selector(move || format!("group-call-invite-{user_id}"))
                .into_any_element()
            }
        }
    }

    /// The box over the call window, while open.
    pub(super) fn group_call_invite_overlay(
        &mut self,
        call: &ActiveGroupCall,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        // A conference made with "Create Call Link" opens on its link.
        if call.conference.as_ref().is_some_and(|c| c.link_open())
            && matches!(self.call_box(), Some(CallBox::None))
        {
            self.open_call_box(CallBox::Invite(InviteBox::new()));
            self.fetch_group_call_invite_people();
        }
        if self.account.passcode.is_locked() {
            return None;
        }
        let step = self.invite_box()?.step;
        let content = match step {
            InviteStep::Picking => self.group_call_invite_picker(call, window, cx)?,
            InviteStep::ConfirmAdd => self.group_call_invite_confirm(call, cx)?,
        };
        Some(call_box(
            "group-call-invite-overlay",
            content,
            cx.listener(|this, _, _, cx| this.close_group_call_invite(cx)),
            cx,
        ))
    }

    fn group_call_invite_picker(
        &mut self,
        call: &ActiveGroupCall,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let field = self.group_call_invite_field(window, cx)?;
        let view = self.group_call_invite_view(cx)?;
        let open = self.invite_box()?;
        let (none_picked, scroll) = (open.picks.is_empty(), open.scroll.clone());
        let conference = call.is_conference();
        let status = if view.people.contacts == ContactsView::Loading
            || view.people.empty == Some(AddPeopleEmpty::SearchLoading)
        {
            Some(None)
        } else if view.people.contacts == ContactsView::Failed {
            Some(Some(keys::Q_PEOPLE_COULDN_T_LOAD_CONTACTS))
        } else {
            view.people.empty.map(|empty| {
                Some(if empty == AddPeopleEmpty::NoContacts {
                    keys::CONTACTS_NOT_FOUND
                } else {
                    keys::BLOCKED_LIST_NOT_FOUND
                })
            })
        };
        let failed = view.people.contacts == ContactsView::Failed;
        let searching = view.people.searching;
        let rows = lines(view, !conference);
        let heights: Vec<Size<Pixels>> = rows
            .iter()
            .map(|line| match line {
                Line::Heading(_) => size(px(0.), px(HEADING)),
                Line::Person { .. } => size(px(0.), px(ROW)),
            })
            .collect();
        // Only the rows in sight are made: the window redraws with the
        // microphone's level all the time.
        let list = (!rows.is_empty()).then(|| {
            v_virtual_list(
                cx.entity(),
                "group-call-invite-rows",
                Rc::new(heights),
                move |this: &mut QiroApp, range, _, cx| {
                    rows.get(range)
                        .unwrap_or_default()
                        .iter()
                        .map(|line| this.group_call_invite_line(line, cx))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&scroll)
            .w_full()
            .flex_1()
            .min_h_0()
        });
        let status = status.map(|text| {
            div()
                .flex_none()
                .py_2()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .text_size(px(13.))
                .text_color(cx.theme().muted_foreground)
                .child(match text {
                    None => crate::ui::scroll_load::waiting_block("group-call-invite-loading")
                        .into_any_element(),
                    Some(text) => tr(text).into_any_element(),
                })
                .children(failed.then(|| {
                    Button::new("group-call-invite-retry")
                        .label(tr(keys::BOT_DOWNLOAD_RETRY))
                        .secondary()
                        .small()
                        .rounded_full()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.fetch_group_call_invite_people();
                            cx.notify();
                        }))
                }))
        });
        let content = div()
            .id("group-call-invite-panel")
            .debug_selector(|| "group-call-invite-panel".into())
            .w_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex_none()
                    .text_base()
                    .font_semibold()
                    .text_center()
                    .child(tr(if conference {
                        keys::GROUP_CALL_INVITE_CONF
                    } else {
                        keys::GROUP_CALL_INVITE_TITLE
                    })),
            )
            // tdesktop hides the link while searching.
            .children(
                (!searching)
                    .then(|| self.conference_link_row(call, cx))
                    .flatten(),
            )
            .child(
                Textarea::new(&field)
                    .aria_label(tr(keys::PARTICIPANT_FILTER))
                    .h(px(FIELD))
                    .flex_none(),
            )
            .child(
                div()
                    .h(px(LIST))
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .children(list)
                    .children(status),
            )
            .child(self.group_call_invite_buttons(
                tr(keys::GROUP_CALL_INVITE_BUTTON),
                none_picked,
                cx.listener(|this, _, window, cx| this.submit_group_call_invite(window, cx)),
                cx.listener(|this, _, _, cx| this.close_group_call_invite(cx)),
            ));
        Some(content.into_any_element())
    }

    /// "They aren't in the group. Add them to it?"
    fn group_call_invite_confirm(
        &self,
        call: &ActiveGroupCall,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let picks = &self.invite_box()?.picks;
        let group = self.group_call_chat(call)?.title.clone();
        let text = match picks.others.as_slice() {
            [user_id] => tr_with(
                keys::GROUP_CALL_ADD_TO_GROUP_ONE,
                &[("user", &self.first_name_of(*user_id)), ("group", &group)],
            ),
            _ => tr_with(
                if picks.members.is_empty() {
                    keys::GROUP_CALL_ADD_TO_GROUP_ALL
                } else {
                    keys::GROUP_CALL_ADD_TO_GROUP_SOME
                },
                &[("group", &group)],
            ),
        };
        Some(
            div()
                .id("group-call-invite-confirm")
                .debug_selector(|| "group-call-invite-confirm".into())
                .w_full()
                .flex()
                .flex_col()
                .gap(px(12.))
                .text_size(px(14.))
                .child(text)
                .child(self.group_call_invite_buttons(
                    tr(keys::PARTICIPANT_INVITE),
                    false,
                    cx.listener(|this, _, window, cx| this.send_group_call_invite(window, cx)),
                    // Back to the people, still picked.
                    cx.listener(|this, _, _, cx| {
                        if let Some(open) = this.invite_box_mut() {
                            open.step = InviteStep::Picking;
                        }
                        cx.notify();
                    }),
                ))
                .into_any_element(),
        )
    }

    fn group_call_invite_buttons(
        &self,
        label: &'static str,
        disabled: bool,
        on_ok: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_cancel: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Div {
        div().flex_none().child(crate::ui::shell::box_buttons(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    Button::new("group-call-invite-cancel")
                        .label(tr(keys::CANCEL))
                        .ghost()
                        .on_click(on_cancel),
                )
                .child(
                    Button::new("group-call-invite-ok")
                        .debug_selector(|| "group-call-invite-ok".into())
                        .label(label)
                        .primary()
                        .disabled(disabled)
                        .on_click(on_ok),
                ),
        ))
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "group_call_invite_tests.rs"]
mod tests;
