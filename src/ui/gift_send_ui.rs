//! "Send a gift": opening the box, its choices and its requests (tdesktop
//! `boxes/star_gift_box.cpp`). The box has two pages: what to give
//! (`gift_send_list`, `GiftBox`) and the picked thing with a message
//! (`gift_send_page`, `SendGiftBox`). A gift is paid with Stars from the
//! balance, only by the button that names the total; Telegram Premium is
//! paid in the payment checkout (`ui/invoice_checkout.rs`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::payments_state::SendGiftInputs;
use super::shell::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_manage::SendPick;
use qiro::lang::{keys, tr};

/// tdesktop `giftBoxGiftRadius`, `giftBoxGiftSkip`
/// (`ui/effects/credits.style`).
pub(super) const TILE_RADIUS: f32 = 16.0;
const TILE_GAP: f32 = 12.0;

/// Three tiles a row, as Qiro's gift box.
pub(super) fn tile_grid() -> Div {
    div().grid().grid_cols(3).gap(px(TILE_GAP))
}

/// Blank tiles that hold a grid's place until its list answers, so the
/// window opens at its full size (DESIGN.md «Окно сразу в полный размер»).
pub(super) fn waiting_tiles(count: usize, height: f32) -> impl Iterator<Item = Skeleton> {
    (0..count).map(move |_| Skeleton::new().h(px(height)).rounded(px(TILE_RADIUS)))
}

/// The same for a list of price rows.
pub(super) fn waiting_rows(count: usize) -> impl Iterator<Item = Skeleton> {
    (0..count).map(|_| Skeleton::new().h(px(28.)).rounded(px(TILE_RADIUS)))
}

impl QiroApp {
    /// Open the dialog for the open chat's user or channel.
    pub(super) fn open_send_gift_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chat = self.session().and_then(|s| s.open_chat_id());
        self.open_send_gift_in(chat, window, cx);
    }

    /// Open the dialog for the user or channel of `chat` (a gift message's
    /// "Send Another Gift").
    pub(super) fn open_send_gift_for(
        &mut self,
        chat: qiro::ids::ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_send_gift_in(Some(chat), window, cx);
    }

    fn open_send_gift_in(
        &mut self,
        chat: Option<qiro::ids::ChatId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sending = self.gift_send_out();
        let opened = chat.and_then(|chat| {
            self.live
                .as_mut()
                .map(|live| live.driver.open_send_gift(chat))
        });
        if matches!(opened, Some(Ok(()))) {
            // Reopening for the send that is out keeps what was typed.
            if !sending {
                self.reset_gift_inputs(false, window, cx);
            }
            self.open_box(DialogKind::SendGift);
        } else if sending && chat.is_some() {
            self.set_note(StatusNote::silent(tr(keys::Q_MONEY_GIFT_IS_BEING_SENT)));
        } else {
            self.set_note(StatusNote::silent(tr(keys::Q_MONEY_OPEN_A_CHAT_WITH_A)));
        }
        cx.notify();
    }

    /// Open the dialog for a user picked by id: the birthday suggestion and
    /// the gift recipient list (tdesktop `ShowStarGiftBox`).
    pub(super) fn open_send_gift_to_user(
        &mut self,
        user_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sending = self.gift_send_out();
        let opened = match self.live.as_mut() {
            Some(live) => live.driver.open_send_gift_to_user(user_id).is_ok(),
            None => self.demo_session.as_mut().is_some_and(|session| {
                let Some(recipient) = session.gift_recipient_user(user_id) else {
                    return false;
                };
                session.payments.gifts_manage.send =
                    qiro::gift_manage::SendGiftState::opened_for(recipient);
                true
            }),
        };
        if opened {
            if !sending {
                self.reset_gift_inputs(false, window, cx);
            }
            self.open_box(DialogKind::SendGift);
        } else if sending {
            self.set_note(StatusNote::silent(tr(keys::Q_MONEY_GIFT_IS_BEING_SENT)));
        } else {
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULDNT_OPEN_THE_GIFTS)));
        }
        cx.notify();
    }

    /// While the box is open, fetch the gift stickers it draws. Derived
    /// from the state each frame; a download asked for or done is skipped.
    pub(in crate::ui) fn sync_send_gift_files(&mut self) {
        let downloads = self
            .session()
            .map(|s| send_gift_downloads(&s.payments.gifts_manage.send))
            .unwrap_or_default();
        if let Some(live) = self.live.as_mut() {
            for id in downloads {
                let _ = live.driver.download_file(id, 8);
            }
            live.driver.load_my_collectibles();
        }
    }

    /// A `sendGift` of the open dialog is out.
    fn gift_send_out(&self) -> bool {
        self.session()
            .is_some_and(|s| s.payments.gifts_manage.send.sending())
    }

    /// A send or buy step begins: the message is emptied and the choices
    /// beside it are replaced whole (`hide_name` preset for a gift to
    /// oneself).
    pub(super) fn reset_gift_inputs(
        &mut self,
        hide_name: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.payments.gift_message_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            // The field is made before the language loads; name it now.
            input.set_placeholder(tr(keys::GIFT_SEND_MESSAGE), window, cx);
        });
        self.reset_gift_choices(hide_name);
    }

    /// The choices beside the message are replaced whole; the typed message
    /// stays (a buy step began from the send box and Back returns to it).
    pub(super) fn reset_gift_choices(&mut self, hide_name: bool) {
        self.payments.gift_inputs = SendGiftInputs {
            hide_name,
            ..SendGiftInputs::default()
        };
    }

    pub(super) fn close_send_gift_dialog(&mut self, cx: &mut Context<Self>) {
        self.close_group_title_emoji(cx);
        if let Some(live) = self.live.as_mut() {
            live.driver.close_send_gift();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.payments.gifts_manage.send.close();
        }
        cx.notify();
    }

    pub(super) fn pick_send_gift(
        &mut self,
        pick: Option<SendPick>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_group_title_emoji(cx);
        if let Some(live) = self.live.as_mut() {
            live.driver.pick_send_gift(pick);
        } else if let Some(session) = self.demo_session.as_mut() {
            session.payments.gifts_manage.send.set_pick(pick);
        }
        let is_self = self
            .session()
            .and_then(|s| s.payments.gifts_manage.send.recipient())
            .is_some_and(|r| r.is_self);
        self.reset_gift_inputs(is_self, window, cx);
        cx.notify();
    }

    /// A gift that is held back: Telegram answers whether it can go, and the
    /// answer picks it or says why not (`gift_transfer_frame_upkeep`).
    pub(super) fn check_send_gift(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .live
            .as_mut()
            .is_some_and(|live| live.driver.check_send_gift(id).is_ok())
        {
            let is_self = self
                .session()
                .and_then(|s| s.payments.gifts_manage.send.recipient())
                .is_some_and(|r| r.is_self);
            self.reset_gift_inputs(is_self, window, cx);
        }
        cx.notify();
    }

    fn retry_send_gift_lists(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut()
            && live.driver.retry_send_gift_lists().is_err()
        {
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULDNT_OPEN_THE_GIFTS)));
        }
        cx.notify();
    }

    pub(super) fn submit_send_gift(&mut self, gift_id: i64, cx: &mut Context<Self>) {
        let text = self
            .payments
            .gift_message_input
            .read(cx)
            .value()
            .to_string();
        let (hide, upgrade) = (
            self.payments.gift_inputs.hide_name,
            self.payments.gift_inputs.pay_upgrade,
        );
        let sent = self
            .live
            .as_mut()
            .map(|live| live.driver.send_star_gift(gift_id, &text, hide, upgrade));
        if let Some(Err(_)) = sent {
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULD_NOT_SEND_THE_GIFT)));
        }
        cx.notify();
    }

    pub(super) fn build_send_gift_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close = QiroShell::on_close_kind(app, shell, DialogKind::SendGift, |this, _, cx| {
            this.close_send_gift_dialog(cx);
        });
        let dialog = dialog.overlay(true).on_close(on_close);
        app.update(cx, |this, cx| {
            let picked = this
                .session()
                .and_then(|s| s.payments.gifts_manage.send.pick());
            match picked {
                Some(pick) => this.gift_send_page(dialog, pick, cx),
                None => this.gift_send_list(dialog, cx),
            }
        })
    }

    /// Why the last try failed; lists that failed are asked again from
    /// here, never from a draw.
    pub(super) fn send_gift_error(&self, cx: &mut Context<Self>) -> Option<Div> {
        let send = &self.session()?.payments.gifts_manage.send;
        let line = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .text_sm()
            .text_color(cx.theme().danger)
            .child(send.error_line()?.to_string());
        Some(line.when(send.lists_failed(), |line| {
            line.child(
                Button::new("gift-lists-retry")
                    .label(tr(keys::BOT_DOWNLOAD_RETRY))
                    .secondary()
                    .rounded_full()
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.retry_send_gift_lists(cx))),
            )
        }))
    }
}

/// The sticker files the open box draws (none while it is closed).
fn send_gift_downloads(send: &qiro::gift_manage::SendGiftState) -> Vec<qiro::ids::FileId> {
    if !send.is_open() {
        return Vec::new();
    }
    send.gifts()
        .iter()
        .filter_map(|g| g.sticker.as_ref())
        .chain(
            send.premium_options()
                .iter()
                .filter_map(|option| option.sticker.as_ref()),
        )
        .chain(
            send.mine()
                .iter()
                .filter_map(|gift| gift.gift.sticker.as_ref()),
        )
        .filter_map(|s| s.display_file_id())
        .collect()
}

crate::ui::shell::register_dialogs! {
    SendGift => DialogSpec::new(
        3950,
        |app| app.session().is_some_and(|s| s.payments.gifts_manage.send.is_open()),
        QiroApp::build_send_gift_dialog,
    )
    .close(|app, _, cx| app.close_send_gift_dialog(cx)),
}
