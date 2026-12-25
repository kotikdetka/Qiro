//! "Gift Stars": the packs for the contact picked in the shared recipient
//! list (`gift_recipients_ui.rs`; tdesktop `boxes/gift_credits_box.cpp`,
//! opened by "Send Stars" on the Stars page). A pack opens the payment checkout
//! (`ui/invoice_checkout.rs`); nothing is paid until Pay there.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::payments_state::GiftPurpose;
use super::shell::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::premium_hub::group_digits;
use qiro::telegram::envelope::format_payment_price;

fn title() -> &'static str {
    tr(keys::GIFT_STARS_SUBTITLE)
}

/// The "Gift Stars" button under the Stars dialog's packs.
pub(super) fn gift_stars_button(cx: &mut Context<QiroApp>) -> AnyElement {
    super::settings_window::rows::link_row_tinted(
        "stars-gift-open",
        Some(IconName::Gift),
        Some(rgb(0xf2544c).into()),
        tr(keys::GIFT_STARS_SUBTITLE),
        None,
        cx.listener(|this, _, window, cx| {
            this.open_gift_recipients_for(GiftPurpose::Stars, window, cx)
        }),
        cx,
    )
}

impl QiroApp {
    /// Open the packs for a person picked in the recipient list.
    pub(super) fn open_stars_gift_for(&mut self, user_id: i64, name: &str, cx: &mut Context<Self>) {
        let opened = self.live.as_mut().map(|live| live.driver.open_stars_gift());
        if !matches!(opened, Some(Ok(()))) {
            self.set_note(StatusNote::error(tr(
                keys::Q_MONEY_COULD_NOT_OPEN_GIFT_STARS,
            )));
            cx.notify();
            return;
        }
        let sent = self
            .live
            .as_mut()
            .map(|live| live.driver.choose_stars_gift_user(user_id, name));
        if !matches!(sent, Some(Ok(_))) {
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULD_NOT_LOAD_THE_STAR)));
        }
        cx.notify();
    }

    pub(super) fn close_stars_gift_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.close_stars_gift();
        }
        cx.notify();
    }

    /// Back from the packs to the recipient list.
    fn stars_gift_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_stars_gift_dialog(cx);
        self.close_kit_dialog_if_done(DialogKind::StarsGift, window, cx);
        self.open_gift_recipients_for(GiftPurpose::Stars, window, cx);
    }

    /// A pack for the picked contact opens the checkout.
    fn buy_gifted_stars(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let invoice = self.session().and_then(|s| {
            let gift = &s.payments.stars_gift;
            let pack = gift.options().get(index)?;
            qiro::payment_invoice::gifted_stars_invoice(pack, gift.target()?.user_id)
        });
        match invoice {
            Some(invoice) => self.start_invoice_checkout(invoice, window, cx),
            None => self.set_status_note(
                StatusNote::silent(tr(keys::Q_MONEY_THAT_STARS_OPTION_IS_NO)),
                cx,
            ),
        }
    }

    pub(super) fn build_stars_gift_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::StarsGift, |this, _, cx| {
                this.close_stars_gift_dialog(cx);
            });
        app.update(cx, |this, cx| {
            let muted = cx.theme().muted_foreground;
            let Some(session) = this.session() else {
                return dialog.overlay(true).on_close(on_close);
            };
            let gift = &session.payments.stars_gift;
            let mut body = div().flex().flex_col().gap_2();
            if let Some(target) = gift.target() {
                body = body.child(div().text_sm().font_semibold().child(tr_with(
                    keys::Q_MONEY_CHOOSE_HOW_MANY_STARS_GETS,
                    &[("name", &target.name.to_string())],
                )));
                if gift.is_loading() {
                    body = body.children(super::gift_send_ui::waiting_rows(8));
                } else if let Some(error) = gift.error() {
                    body = body.child(div().text_sm().child(error.to_string()));
                } else if gift.options().is_empty() {
                    body = body.child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(tr(keys::Q_MONEY_NO_OPTIONS_AVAILABLE)),
                    );
                }
                for (ix, pack) in gift.options().iter().enumerate() {
                    body =
                        body.child(
                            div()
                                .id(("stars-gift-pack", ix as u64))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .px_2()
                                .py_1()
                                .rounded(px(16.))
                                .bg(super::chat_theme::fill_muted())
                                .cursor_pointer()
                                .tab_index(0)
                                .role(gpui_kit::Role::Button)
                                .aria_label(tr_with(
                                    keys::Q_LEFTOVERS_GIFT_STARS_FOR,
                                    &[
                                        ("count", &group_digits(pack.star_count)),
                                        (
                                            "price",
                                            &(format_payment_price(&pack.currency, pack.amount))
                                                .to_string(),
                                        ),
                                    ],
                                ))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.buy_gifted_stars(ix, window, cx);
                                }))
                                .child(div().text_sm().font_medium().child(
                                    crate::ui::earn::star_text(format!(
                                        "\u{2B50} {}",
                                        group_digits(pack.star_count)
                                    )),
                                ))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(muted)
                                        .child(format_payment_price(&pack.currency, pack.amount)),
                                ),
                        );
                }
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(tr(keys::Q_MONEY_YOU_PAY_IN_THE_CHECKOUT)),
                );
            }
            // No footer Close: the header ✕ closes (mokaGram MakeHeaderButton).
            let body = std::rc::Rc::new(std::cell::Cell::new(Some(body.into_any_element())));
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(title()))
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |content, _, _| {
                        content.child(body.take().unwrap_or_else(|| div().into_any_element()))
                    },
                ))
                .on_back(cx.listener(|this, _, window, cx| this.stars_gift_back(window, cx)))
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    /// "Gift Stars": pick a pack for the chosen contact.
    StarsGift => DialogSpec::new(
        3750,
        |app| app.session().is_some_and(|s| s.payments.stars_gift.is_open()),
        QiroApp::build_stars_gift_dialog,
    )
    .close(|app, _, cx| app.close_stars_gift_dialog(cx)),
}
