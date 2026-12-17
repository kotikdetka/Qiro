//! «Информация о сообщении» from the message menu (Qiro
//! `qiro_message_info.cpp`): the message's id, chat, dates, forward
//! origin and views in one card, with Copy for all of it.
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use super::super::settings_window::rows::card;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{Key, keys, tr};
use qiro::extras::{MessageInfo, info_text};
use qiro::telegram::envelope::MessageOrigin;
use std::cell::Cell;
use std::rc::Rc;

/// The box's rows, taken when it opens, and whether Copy was pressed.
pub(in crate::ui) struct MessageInfoBox {
    rows: Vec<(Key, String)>,
    copied: bool,
}

impl QiroApp {
    fn message_info(&self, chat_id: ChatId, message_id: MessageId) -> Option<MessageInfo> {
        let session = self.session()?;
        let message = session
            .histories
            .get(&chat_id.0)?
            .messages
            .get(&message_id.0)?;
        let chat_title = |id: ChatId| session.chats.get(&id.0).map(|c| c.title.clone());
        let forward_from = message.forward_info.as_ref().map(|f| match &f.origin {
            MessageOrigin::User { user_id } => session
                .users
                .get(&user_id.0)
                .map(|u| u.display_name())
                .unwrap_or_default(),
            MessageOrigin::HiddenUser { sender_name } => sender_name.clone(),
            MessageOrigin::Chat { chat_id, .. } | MessageOrigin::Channel { chat_id, .. } => {
                chat_title(*chat_id).unwrap_or_default()
            }
        });
        Some(MessageInfo {
            message_id: message.id.0,
            chat_title: chat_title(chat_id).unwrap_or_default(),
            chat_id: chat_id.0,
            date: message.date,
            edit_date: message.extras.edit_date,
            forward_from,
            forward_date: message.forward_info.as_ref().map_or(0, |f| f.date),
            views: message
                .interaction_info
                .as_ref()
                .map_or(0, |i| i.view_count),
        })
    }

    pub(in crate::ui) fn open_message_info(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        cx: &mut Context<Self>,
    ) {
        let Some(info) = self.message_info(chat_id, message_id) else {
            return;
        };
        self.message_ui.message_info = Some(MessageInfoBox {
            rows: info.rows(),
            copied: false,
        });
        cx.notify();
    }

    fn close_message_info(&mut self, cx: &mut Context<Self>) {
        self.message_ui.message_info = None;
        cx.notify();
    }

    fn copy_message_info(&mut self, cx: &mut Context<Self>) {
        let Some(info) = self.message_ui.message_info.as_mut() else {
            return;
        };
        let rows: Vec<_> = info.rows.iter().map(|(k, v)| (tr(*k), v.clone())).collect();
        cx.write_to_clipboard(ClipboardItem::new_string(info_text(&rows)));
        info.copied = true;
        cx.notify();
    }

    fn build_message_info_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::MessageInfo, |this, _, cx| {
                this.close_message_info(cx);
            });
        app.update(cx, |this, cx| {
            let Some(info) = this.message_ui.message_info.as_ref() else {
                return dialog.on_close(on_close);
            };
            let muted = cx.theme().muted_foreground;
            let rows = info.rows.iter().map(|(key, value)| {
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_xs().text_color(muted).child(tr(*key)))
                    .child(div().text_sm().child(value.clone()))
            });
            let body = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(card(cx).px_4().py_3().gap_3().children(rows))
                .child(
                    Button::new("message-info-copy")
                        .primary()
                        .rounded_full()
                        .w_full()
                        .h(px(44.))
                        .label(tr(if info.copied {
                            keys::Q_EXTRAS_INFO_COPIED
                        } else {
                            keys::Q_EXTRAS_INFO_COPY
                        }))
                        .on_click(cx.listener(|this, _, _, cx| this.copy_message_info(cx))),
                )
                .into_any_element();
            let body = Rc::new(Cell::new(Some(body)));
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(tr(
                    keys::Q_EXTRAS_MESSAGE_INFO,
                )))
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |content, _, _| {
                        content.child(body.take().unwrap_or_else(|| div().into_any_element()))
                    },
                ))
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    MessageInfo => DialogSpec::new(
        5470,
        |app| app.message_ui.message_info.is_some(),
        QiroApp::build_message_info_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_message_info(cx)),
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-message-info").setup(|app, _, cx| {
        let chat = ChatId(11);
        if let Some(session) = app.demo_session.as_mut() {
            session.open_chat(chat);
        }
        app.sync_chat_ui(cx);
        let last = app
            .session()
            .and_then(|s| s.histories.get(&chat.0))
            .and_then(|h| h.messages.keys().max().copied());
        if let Some(id) = last {
            app.open_message_info(chat, MessageId(id), cx);
        }
    }),
];
