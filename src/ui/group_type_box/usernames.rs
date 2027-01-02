//! The Type box's "Link order" list (tdesktop `UsernamesList`): every
//! username with its state; the editable one focuses the link field, the
//! others show or hide after a confirmation, active ones drag to reorder,
//! and each copies its link from the context menu.
#![deny(clippy::indexing_slicing)]

use super::sections::{about, heading};
use super::{GroupTypeBox, TypeBoxFacts};
use crate::ui::app::QiroApp;
use crate::ui::pressable::action_row;
use crate::ui::settings_window::rows;
use crate::ui::status_note::StatusNote;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use qiro::group_type::{ACTIVE_USERNAMES_MAX, display_order, reorder_active, username_row_status};
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, trn};
use qiro::state::UsernameToggleError;

/// A username being dragged to a new place.
#[derive(Clone)]
struct UsernameDrag {
    name: String,
}

impl Render for UsernameDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .rounded(px(16.))
            .bg(cx.theme().secondary)
            .text_sm()
            .child(format!("@{}", self.name))
    }
}

impl QiroApp {
    pub(super) fn group_type_usernames(
        &self,
        type_box: &GroupTypeBox,
        facts: &TypeBoxFacts,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let lists = self.session()?.chat_usernames(facts.chat_id)?;
        if !lists.is_manageable() {
            return None;
        }
        let active = display_order(&type_box.draft.order, &lists.active);
        let rows: Vec<(String, bool)> = active
            .iter()
            .map(|name| (name.clone(), true))
            .chain(lists.disabled.iter().map(|name| (name.clone(), false)))
            .collect();
        let chat_id = facts.chat_id;
        let mut list = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading(tr(keys::CHANNEL_USERNAMES_SUBTITLE), cx));
        let mut names = rows::card(cx).p_1();
        for (name, is_active) in rows {
            let editable = name == facts.editable;
            names = names.child(self.group_username_row(chat_id, name, editable, is_active, cx));
        }
        list = list.child(names);
        if let Some(error) = self.username_toggle_error(chat_id) {
            list = list.child(
                div()
                    .text_size(px(13.))
                    .text_color(cx.theme().danger)
                    .child(error),
            );
        }
        Some(
            list.child(about(tr(keys::CHANNEL_USERNAMES_DESCRIPTION), cx))
                .into_any_element(),
        )
    }

    fn group_username_row(
        &self,
        chat_id: ChatId,
        name: String,
        editable: bool,
        is_active: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let click_name = name.clone();
        let drop_name = name.clone();
        username_row(
            "group-type-username",
            name,
            tr(username_row_status(editable, is_active)),
            is_active,
            move |this, dragged, cx| this.drop_group_type_username(dragged, &drop_name, cx),
            move |this, window, cx| {
                if editable {
                    if let Some(type_box) = this.group_type_box() {
                        type_box
                            .link_input
                            .update(cx, |input, cx| input.focus(window, cx));
                    }
                } else {
                    this.confirm_group_type_toggle(
                        chat_id,
                        click_name.clone(),
                        !is_active,
                        window,
                        cx,
                    );
                }
            },
            cx,
        )
    }

    fn drop_group_type_username(&mut self, dragged: &str, onto: &str, cx: &mut Context<Self>) {
        let active = self
            .group_edit_box()
            .and_then(|edit| self.session()?.chat_usernames(edit.chat_id))
            .map(|lists| lists.active.clone())
            .unwrap_or_default();
        let Some(type_box) = self.group_edit_box_mut().and_then(|e| e.type_box_mut()) else {
            return;
        };
        let shown = display_order(&type_box.draft.order, &active);
        if let Some(order) = reorder_active(&shown, dragged, onto) {
            type_box.draft.order = order;
            cx.notify();
        }
    }

    /// tdesktop's confirmation before a link is shown or hidden; the
    /// change is sent at once, as tdesktop does.
    fn confirm_group_type_toggle(
        &mut self,
        chat_id: ChatId,
        name: String,
        show: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = tr(if show {
            keys::CHANNEL_USERNAMES_ACTIVATE_DESCRIPTION
        } else {
            keys::CHANNEL_USERNAMES_DEACTIVATE_DESCRIPTION
        });
        confirm_username_toggle(text, show, window, cx, move |this, cx| {
            this.toggle_group_type_username(chat_id, &name, show, cx);
        });
    }

    fn toggle_group_type_username(
        &mut self,
        chat_id: ChatId,
        name: &str,
        show: bool,
        cx: &mut Context<Self>,
    ) {
        // The alert's answer is for the Edit box that asked: it closed (or
        // moved to another chat) while the alert was open, so nothing goes.
        if self
            .group_edit_box()
            .is_none_or(|edit| edit.chat_id != chat_id)
        {
            return;
        }
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(keys::Q_PEOPLE_DEMO_MODE_THIS_NEEDS_A)));
            cx.notify();
            return;
        };
        live.driver.session.groups.group_type.toggle_error = None;
        if live
            .driver
            .toggle_group_username(chat_id, name, show)
            .is_err()
        {
            self.set_note(StatusNote::error(tr(
                keys::Q_PEOPLE_COULDNT_SEND_THE_CHANGE_TRY,
            )));
        }
        cx.notify();
    }

    fn username_toggle_error(&self, chat_id: ChatId) -> Option<String> {
        let (chat, error) = self.session()?.groups.group_type.toggle_error?;
        (chat == chat_id).then(|| toggle_error_text(error))
    }
}

/// One username of a list: its state at the end, a click on it, a drag to
/// another place while it is active, and its link in the context menu.
pub(in crate::ui) fn username_row(
    id: &str,
    name: String,
    status: &'static str,
    is_active: bool,
    on_drop: impl Fn(&mut QiroApp, &str, &mut Context<QiroApp>) + 'static,
    on_click: impl Fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>) + 'static,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let theme = cx.theme();
    let (fg, muted) = (theme.foreground, theme.muted_foreground);
    let owner = cx.entity().downgrade();
    let drag = UsernameDrag { name: name.clone() };
    action_row(
        SharedString::from(format!("{id}-{name}")),
        None,
        format!("@{name}"),
        false,
        cx,
    )
    .text_color(if is_active { fg } else { muted })
    .child(div().flex_1())
    .child(div().text_size(px(13.)).text_color(muted).child(status))
    .when(is_active, |row| {
        row.cursor_move()
            .on_drag(drag, |drag: &UsernameDrag, _, _, cx| {
                cx.new(|_| drag.clone())
            })
            .on_drop(cx.listener(move |this, drag: &UsernameDrag, _, cx| {
                on_drop(this, &drag.name, cx);
            }))
    })
    .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
    .context_menu(move |menu, _, _| {
        let owner = owner.clone();
        let name = name.clone();
        menu.item(
            PopupMenuItem::new(tr(keys::GROUP_INVITE_CONTEXT_COPY)).on_click(move |_, _, cx| {
                let _ = owner.update(cx, |this, cx| this.copy_group_type_username(&name, cx));
            }),
        )
    })
    .into_any_element()
}

/// The question before a link is shown or hidden.
pub(in crate::ui) fn confirm_username_toggle(
    text: &'static str,
    show: bool,
    window: &mut Window,
    cx: &mut Context<QiroApp>,
    confirmed: impl Fn(&mut QiroApp, &mut Context<QiroApp>) + Clone + 'static,
) {
    let app = cx.entity().downgrade();
    window.open_alert_dialog(cx, move |alert, _, _| {
        let app = app.clone();
        let confirmed = confirmed.clone();
        alert
            .description(text)
            .ok_text(tr(if show {
                keys::USERNAMES_ACTIVATE_CONFIRM
            } else {
                keys::USERNAMES_DEACTIVATE_CONFIRM
            }))
            .cancel_text(tr(keys::CANCEL))
            .show_cancel(true)
            .on_ok(move |_, _, cx| {
                let _ = app.update(cx, |this, cx| confirmed(this, cx));
                true
            })
    });
}

pub(in crate::ui) fn toggle_error_text(error: UsernameToggleError) -> String {
    match error {
        UsernameToggleError::TooMany => {
            trn(keys::USERNAMES_ACTIVATE_ERROR, ACTIVE_USERNAMES_MAX).replace("**", "")
        }
        UsernameToggleError::Flood => tr(keys::FLOOD_ERROR).to_string(),
        UsernameToggleError::Other => tr(keys::Q_PEOPLE_COULDNT_SEND_THE_CHANGE_TRY).to_string(),
    }
}
