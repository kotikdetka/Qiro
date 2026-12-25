//! The chats of a scope that keep their own notification settings (tdesktop
//! `settings_notifications_type.cpp`, `ExceptionsController`): add one, open
//! or remove each, remove them all.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::chrome::chat_picker::{ChatPicker, PickChat};
use crate::ui::chrome::person_row::waiting_people;
use crate::ui::pressable::PressableDiv;
use crate::ui::privacy::remove_button;
use crate::ui::settings_window::rows::{ROW_CAPTION_SIZE, danger_row, icon_row};
use crate::ui::shell::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::Dialog;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{Session, scope_for_chat_kind};

/// The chats that can still become an exception of `scope`.
fn addable(session: &Session, scope: NotificationSettingsScope, taken: &[i64]) -> Vec<PickChat> {
    session
        .ordered_chats()
        .into_iter()
        .filter(|chat| {
            scope_for_chat_kind(&chat.kind) == scope
                && !session.is_saved_messages(chat.id)
                && !session.is_replies_chat(chat.id)
                && !taken.contains(&chat.id.0)
        })
        .map(|chat| PickChat::new(chat.id.0, chat.title.clone()))
        .collect()
}

impl QiroApp {
    fn exception_ids(&self, scope: NotificationSettingsScope) -> Option<&Vec<i64>> {
        self.session()?
            .settings
            .notification_exceptions
            .get(&scope)?
            .data()
    }

    /// The opened list of one scope: "Add an exception", a row for each
    /// chat, "Delete all exceptions".
    pub(super) fn exceptions_list(
        &self,
        cx: &mut Context<Self>,
        scope: NotificationSettingsScope,
    ) -> AnyElement {
        let note = |cx: &App| {
            div()
                .px(px(8.))
                .py_1()
                .text_size(ROW_CAPTION_SIZE)
                .text_color(cx.theme().muted_foreground)
        };
        // The rows' photos stand under the page's titles (`ROW_TEXT_X`).
        let list = div()
            .id(("notification-exceptions", scope as u64))
            .flex()
            .flex_col()
            .px(px(14.))
            .pb_2();
        let Some(ids) = self.exception_ids(scope) else {
            let failed = self
                .session()
                .and_then(|s| s.settings.notification_exceptions.get(&scope))
                .is_some_and(|fetch| fetch.error().is_some());
            // On its way (asked by the page, again after a drop), or failed:
            // then a Retry, never a request every frame.
            if !failed {
                return list.children(waiting_people(2)).into_any_element();
            }
            return list
                .child(note(cx).child(tr(keys::Q_PREFS_EXCEPTIONS_UNAVAILABLE_REOPEN_THE_DIALOG)))
                .child(
                    Button::new(format!("scope-exceptions-retry-{scope:?}"))
                        .label(tr(keys::BOT_DOWNLOAD_RETRY))
                        .secondary()
                        .rounded_full()
                        .small()
                        .self_start()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(live) = this.live.as_mut() {
                                let _ = live.driver.retry_notification_exceptions(scope);
                            }
                            cx.notify();
                        })),
                )
                .into_any_element();
        };
        let rows: Vec<AnyElement> = ids
            .iter()
            .map(|&id| self.exception_row(ChatId(id), cx))
            .collect();
        let empty = rows.is_empty();
        let add = icon_row(
            format!("notification-exception-add-{scope:?}"),
            IconName::Plus,
            tr(keys::NOTIFICATION_EXCEPTIONS_ADD),
            IconName::ChevronRight,
            cx.listener(move |this, _, _, cx| {
                this.notify.open_add_exception(scope);
                cx.notify();
            }),
            cx,
        );
        let clear = (rows.len() > 1).then(|| {
            danger_row(
                format!("notification-exceptions-clear-{scope:?}"),
                IconName::Delete,
                tr(keys::NOTIFICATION_EXCEPTIONS_CLEAR),
                cx.listener(move |this, _, window, cx| {
                    this.confirm_clear_exceptions(scope, window, cx);
                }),
                cx,
            )
        });
        div()
            .flex()
            .flex_col()
            .child(add)
            .child(list.children(rows).when(empty, |list| {
                list.child(note(cx).child(tr(keys::Q_PREFS_NO_EXCEPTIONS_EVERY_CHAT_USES)))
            }))
            .children(clear)
            .into_any_element()
    }

    /// One exception: the chat, whether it notifies, and "Remove". A click
    /// opens its notification settings.
    fn exception_row(&self, chat: ChatId, cx: &mut Context<Self>) -> AnyElement {
        let id = chat.0;
        let session = self.session();
        let summary = session.and_then(|s| s.chats.get(&id));
        let title = summary.map_or_else(
            || tr_with(keys::Q_PREFS_CHAT, &[("id", &id.to_string())]),
            |chat| chat.title.clone(),
        );
        let muted = session
            .zip(summary)
            .is_some_and(|(session, chat)| session.effective_muted(chat));
        let status = tr(if muted {
            keys::NOTIFICATION_EXCEPTIONS_MUTED
        } else {
            keys::NOTIFICATION_EXCEPTIONS_UNMUTED
        });
        let row = ("notification-exception", id as u64);
        self.peer_row_with(row, id, title.clone(), status, cx)
            .role(Role::Button)
            .aria_label(format!("{title}, {status}"))
            .tab_index(0)
            .pressable(cx.theme())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_mute_menu_for(chat, false, cx);
            }))
            .child(
                remove_button(format!("exception-reset-{id}"), cx).on_click(cx.listener(
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.reset_notification_exception(chat, cx);
                    },
                )),
            )
            .into_any_element()
    }

    /// "Delete all exceptions", after a question.
    fn confirm_clear_exceptions(
        &mut self,
        scope: NotificationSettingsScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let app = app.clone();
            alert
                .title(tr(keys::NOTIFICATION_EXCEPTIONS_CLEAR))
                .description(tr(keys::NOTIFICATION_EXCEPTIONS_CLEAR_SURE))
                .ok_text(tr(keys::NOTIFICATION_EXCEPTIONS_CLEAR_BUTTON))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| {
                        let ids = this.exception_ids(scope).cloned().unwrap_or_default();
                        for id in ids {
                            this.reset_notification_exception(ChatId(id), cx);
                        }
                    });
                    true
                })
        });
    }

    /// Puts one chat back on its scope's settings
    /// (`setChatNotificationSettings` with every `use_default_*` flag set).
    pub(in crate::ui) fn reset_notification_exception(
        &mut self,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = self.live.as_mut() {
            let result = live.driver.reset_chat_notification_settings(chat_id);
            self.set_note(match result {
                Ok(_) => StatusNote::silent(tr(keys::Q_PREFS_EXCEPTION_RESET)),
                Err(_) => StatusNote::error(tr(keys::Q_PREFS_COULD_NOT_RESET_EXCEPTION)),
            });
        } else if let Some(session) = self.demo_session.as_mut() {
            // Screenshot demo: apply locally so the list reflects it.
            if let Some(chat) = session.chats.get_mut(&chat_id.0) {
                chat.notification_settings = ChatNotificationSettings::default();
            }
            for list in session.settings.notification_exceptions.values_mut() {
                if let Some(list) = list.data_mut() {
                    list.retain(|id| *id != chat_id.0);
                }
            }
            self.set_note(StatusNote::silent(tr(keys::Q_PREFS_EXCEPTION_RESET_2)));
        }
        cx.notify();
    }

    /// "Add an exception": a chat of the scope; its notification settings
    /// open in the same place.
    fn build_add_exception_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::AddException, |this, _, cx| {
                this.notify.close_add_exception();
                cx.notify();
            });
        let chats = {
            let this = app.read(cx);
            this.notify
                .add_exception()
                .and_then(|scope| {
                    let taken = this.exception_ids(scope).map_or(&[][..], Vec::as_slice);
                    Some(addable(this.session()?, scope, taken))
                })
                .unwrap_or_default()
        };
        let app = app.clone();
        crate::ui::forward_box::box_frame(dialog, tr(keys::NOTIFICATION_EXCEPTIONS_ADD), 14.)
            .content(move |content, _, _| {
                content.child(ChatPicker::new(
                    app.clone(),
                    "notification-exception-pick",
                    chats.clone(),
                    |this, id, _, cx| this.open_mute_menu_for(ChatId(id), false, cx),
                ))
            })
            .on_close(on_close)
    }
}

crate::ui::shell::register_dialogs! {
    /// The chat an exception is added for.
    AddException => DialogSpec::new(
        2942,
        |app| app.notify.add_exception().is_some(),
        QiroApp::build_add_exception_dialog,
    )
    .close(|app, _, cx| {
        app.notify.close_add_exception();
        cx.notify();
    }),
}

#[cfg(any(test, feature = "demo-capture"))]
impl QiroApp {
    /// The first private chats as exceptions, the list opened; with
    /// `adding`, the box that adds one more.
    pub(in crate::ui) fn demo_notification_exceptions(&mut self, adding: bool) {
        let scope = NotificationSettingsScope::PrivateChats;
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let ids = addable(session, scope, &[]);
        let ids = ids
            .iter()
            .take(if adding { 1 } else { 2 })
            .map(|chat| chat.id)
            .collect();
        session
            .settings
            .notification_exceptions
            .insert(scope, qiro::state::fetch::Fetch::Ready(ids));
        self.notify.defaults_exceptions_scope = Some(scope);
        if adding {
            self.notify.open_add_exception(scope);
        }
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "exceptions_tests.rs"]
mod tests;
