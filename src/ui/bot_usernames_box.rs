//! An owned bot's usernames (tdesktop `UsernamesBox` for a bot): the link
//! that can't be edited, then every username, shown or hidden after a
//! question and dragged into order. Each change goes out at once.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::edit_peer_parts::{
    EditItem, edit_box, edit_button, edit_error, edit_footer, edit_row, edit_value,
};
use super::fragment_link::text_with_link;
use super::group_type_box::usernames::{confirm_username_toggle, toggle_error_text, username_row};
use super::settings_window::rows;
use super::shell::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::group_type::{display_order, reorder_active};
use qiro::lang::{keys, tr};

/// tdesktop `st::boxWidth`.
const BOX_WIDTH: f32 = 320.;

impl QiroApp {
    /// The bot's active usernames in the order to show, then the hidden ones.
    fn bot_usernames(&self, bot_id: i64) -> (Vec<String>, Vec<String>) {
        let Some(session) = self.session() else {
            return Default::default();
        };
        let Some(bot) = session.user(bot_id) else {
            return Default::default();
        };
        let draft = session.bots.owned.usernames.order_of(bot_id);
        (
            display_order(draft, &bot.active_usernames),
            bot.disabled_usernames.clone(),
        )
    }

    /// "Public Link" in the bot's edit box: the link, or how many of the
    /// links are shown.
    pub(super) fn bot_usernames_row(
        &self,
        bot_id: i64,
        cx: &mut Context<Self>,
    ) -> Option<EditItem> {
        let (active, hidden) = self.bot_usernames(bot_id);
        let total = active.len() + hidden.len();
        let (label, value) = match active.first() {
            _ if total > 1 => (
                keys::MANAGE_PEER_BOT_PUBLIC_LINKS,
                format!("{}/{total}", active.len()),
            ),
            Some(name) => (keys::MANAGE_PEER_BOT_PUBLIC_LINK, format!("t.me/{name}")),
            None => return None,
        };
        Some(EditItem::row(
            edit_row("bot-edit-usernames", IconName::Link, tr(label), false, cx)
                .child(edit_value(value, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dialogs.bot_usernames_box = Some(bot_id);
                    this.open_box(DialogKind::BotUsernames);
                    cx.notify();
                })),
        ))
    }

    pub(super) fn close_bot_usernames(&mut self, cx: &mut Context<Self>) {
        if self.dialogs.bot_usernames_box.take().is_some() {
            cx.notify();
        }
    }

    fn bot_usernames_body(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let bot_id = self.dialogs.bot_usernames_box?;
        let (active, hidden) = self.bot_usernames(bot_id);
        let session = self.session()?;
        let link = session.payments.hub.fragment.link.clone();
        let editable = session.user(bot_id)?.editable_username.clone();
        let error = session.bots.owned.usernames.error_of(bot_id);
        let only_link = match active.as_slice() {
            [only] => *only == editable,
            _ => false,
        };
        let muted = cx.theme().muted_foreground;
        let field = div()
            .mx(px(24.))
            .h(px(44.))
            .px(px(14.))
            .flex()
            .items_center()
            .rounded(px(12.))
            .bg(cx.theme().tokens.group_box)
            .text_sm()
            .text_color(muted)
            .child(div().truncate().child(format!("@{editable}")));
        let about = link.map(|url| {
            let (before, after) = tr(keys::BOT_USERNAME_DESCRIPTION1)
                .split_once("{link}")
                .unwrap_or_default();
            div()
                .px(px(24.))
                .text_size(px(13.))
                .text_color(muted)
                .child(text_with_link(
                    "bot-usernames-fragment",
                    before,
                    tr(keys::BOT_USERNAME_DESCRIPTION1_LINK),
                    after,
                    url,
                    cx.entity().downgrade(),
                    cx,
                ))
        });
        let rows = active
            .into_iter()
            .map(|name| (name, true))
            .chain(hidden.into_iter().map(|name| (name, false)))
            .map(|(name, is_active)| {
                // The one shown link stays (tdesktop `hasActiveAuction`).
                let fixed = is_active && only_link;
                let (click, onto) = (name.clone(), name.clone());
                username_row(
                    "bot-username",
                    name,
                    tr(if is_active {
                        keys::USERNAMES_ACTIVE
                    } else {
                        keys::USERNAMES_NON_ACTIVE
                    }),
                    is_active,
                    move |this, dragged, cx| this.drop_bot_username(bot_id, dragged, &onto, cx),
                    move |_, window, cx| {
                        if fixed {
                            return;
                        }
                        let name = click.clone();
                        let text = tr(if is_active {
                            keys::BOT_USERNAMES_DEACTIVATE_DESCRIPTION
                        } else {
                            keys::BOT_USERNAMES_ACTIVATE_DESCRIPTION
                        });
                        confirm_username_toggle(text, !is_active, window, cx, move |this, cx| {
                            this.toggle_bot_username(bot_id, &name, !is_active, cx);
                        });
                    },
                    cx,
                )
            })
            .collect::<Vec<_>>();
        Some(
            div()
                .id("bot-usernames-box")
                .debug_selector(|| "bot-usernames-box".into())
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(field)
                .children(about)
                .child(
                    div()
                        .px(px(10.))
                        .child(rows::section_heading(tr(keys::USERNAMES_SUBTITLE), cx)),
                )
                .child(div().px(px(10.)).child(rows::card(cx).p_1().children(rows)))
                .children(error.map(|error| edit_error(toggle_error_text(error), cx)))
                .child(
                    div()
                        .px(px(10.))
                        .child(rows::card_note(tr(keys::BOT_USERNAMES_DESCRIPTION), cx)),
                )
                .into_any_element(),
        )
    }

    fn drop_bot_username(
        &mut self,
        bot_id: i64,
        dragged: &str,
        onto: &str,
        cx: &mut Context<Self>,
    ) {
        let (active, _) = self.bot_usernames(bot_id);
        if let Some(order) = reorder_active(&active, dragged, onto) {
            let sent = self
                .live
                .as_mut()
                .map(|live| live.driver.reorder_bot_usernames(bot_id, order));
            self.bot_usernames_sent(sent, cx);
        }
    }

    fn toggle_bot_username(&mut self, bot_id: i64, name: &str, show: bool, cx: &mut Context<Self>) {
        // The answer is for the box that asked: it closed meanwhile, so
        // nothing goes.
        if self.dialogs.bot_usernames_box == Some(bot_id) {
            let sent = self
                .live
                .as_mut()
                .map(|live| live.driver.toggle_bot_username(bot_id, name, show));
            self.bot_usernames_sent(sent, cx);
        }
    }

    /// Says what went wrong with a send; `None` is the demo, with no driver.
    fn bot_usernames_sent(
        &mut self,
        sent: Option<Result<(), qiro::connect::ConnectSendError>>,
        cx: &mut Context<Self>,
    ) {
        match sent {
            Some(Ok(())) => {}
            Some(Err(_)) => self.set_note(StatusNote::error(tr(
                keys::Q_PEOPLE_COULDNT_SEND_THE_CHANGE_TRY,
            ))),
            None => self.set_note(StatusNote::info(tr(keys::Q_PEOPLE_DEMO_MODE_THIS_NEEDS_A))),
        }
        cx.notify();
    }

    fn build_bot_usernames_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::BotUsernames, |this, _, cx| {
                this.close_bot_usernames(cx);
            });
        app.update(cx, |_, cx| {
            let body_app = cx.entity();
            edit_box(dialog, tr(keys::BOT_USERNAME_TITLE))
                .w(px(BOX_WIDTH))
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |content, _, cx| {
                        let body = body_app
                            .update(cx, |this, cx| this.bot_usernames_body(cx))
                            .unwrap_or_else(|| div().into_any_element());
                        content.child(body)
                    },
                ))
                .footer(edit_footer().child(
                    edit_button("bot-usernames-close", tr(keys::CLOSE), cx).on_click(cx.listener(
                        |this, _, window, cx| {
                            this.close_bot_usernames(cx);
                            this.close_kit_dialog_if_done(DialogKind::BotUsernames, window, cx);
                        },
                    )),
                ))
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    BotUsernames => DialogSpec::new(
        5419,
        |app| app.dialogs.bot_usernames_box.is_some(),
        QiroApp::build_bot_usernames_dialog,
    )
    .close(|app, _, cx| app.close_bot_usernames(cx)),
}
