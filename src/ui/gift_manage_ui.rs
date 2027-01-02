//! Owner actions on received gifts: pin, upgrade, transfer, resale price
//! and collections (tdesktop `info/peer_gifts/*` and the gift view box in
//! `boxes/star_gift_box.cpp`). Shown in the received-gifts dialog for the
//! signed-in user's own gifts only. Upgrade and transfer spend Stars, so
//! each opens an inline confirmation that names the price.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::gift_manage::GiftManageState;
use qiro::lang::{keys, tr, tr_with};
use qiro::premium_hub::gift_view::GiftForm;
use qiro::premium_hub::group_digits;

pub(super) fn stars(n: i64) -> String {
    tr_with(keys::Q_MONEY_STARS_4, &[("group_digits", &group_digits(n))])
}

pub(super) fn hint(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(super::earn::star_text(text))
}

impl QiroApp {
    pub(super) fn gift_manage_mut(&mut self) -> Option<&mut GiftManageState> {
        if let Some(live) = self.live.as_mut() {
            Some(&mut live.driver.session.payments.gifts_manage)
        } else {
            self.demo_session
                .as_mut()
                .map(|s| &mut s.payments.gifts_manage)
        }
    }

    /// Show `form` in the open gift's panel (or close the open one) and
    /// prefill the price input.
    pub(super) fn set_gift_form(
        &mut self,
        form: Option<GiftForm>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let price = match (&form, self.session()) {
            (Some(GiftForm::Resale { .. }), Some(s)) => {
                let hub = &s.payments.hub;
                hub.received
                    .view
                    .selected()
                    .and_then(|id| hub.received.rows.iter().find(|g| g.id == id))
                    .filter(|g| g.manage.listed && !g.manage.resale_gram_only)
                    .map(|g| g.manage.resale_star_count.to_string())
            }
            _ => None,
        };
        self.payments.gift_price_input.update(cx, |input, cx| {
            input.set_value(price.unwrap_or_default(), window, cx)
        });
        if let Some(hub) = self.hub_mut() {
            hub.received.view.set_form(form);
        }
        cx.notify();
    }

    pub(super) fn note_gift_refused(&mut self, text: &str) {
        self.set_note(StatusNote::error(text));
    }

    pub(super) fn pin_received_gift(&mut self, id: &str, pinned: bool, cx: &mut Context<Self>) {
        let sent = self
            .live
            .as_mut()
            .map(|live| live.driver.set_gift_pinned(id, pinned));
        if let Some(Err(_)) = sent {
            self.note_gift_refused(tr(keys::Q_MONEY_COULD_NOT_CHANGE_THE_PINNED));
        } else if pinned {
            self.set_note(StatusNote::info(tr(keys::GIFT_PINNED_DONE)));
        }
        cx.notify();
    }

    pub(super) fn toggle_keep_details(&mut self, cx: &mut Context<Self>) {
        if let Some(GiftForm::Upgrade { keep_details, .. }) =
            self.hub_mut().and_then(|h| h.received.view.form_mut())
        {
            *keep_details = !*keep_details;
        }
        cx.notify();
    }

    pub(super) fn confirm_upgrade(&mut self, id: &str, keep_details: bool, cx: &mut Context<Self>) {
        let sent = self
            .live
            .as_mut()
            .map(|live| live.driver.upgrade_received_gift(id, keep_details));
        if let Some(Err(_)) = sent {
            self.note_gift_refused(tr(keys::Q_MONEY_COULD_NOT_UPGRADE_THE_GIFT));
        }
        cx.notify();
    }

    pub(super) fn confirm_resale(&mut self, id: &str, price: Option<i64>, cx: &mut Context<Self>) {
        let sent = self
            .live
            .as_mut()
            .map(|live| live.driver.set_received_gift_resale_price(id, price));
        if let Some(Err(_)) = sent {
            self.note_gift_refused(tr(keys::Q_MONEY_COULD_NOT_CHANGE_THE_RESALE));
        }
        cx.notify();
    }

    pub(super) fn change_collection_membership(
        &mut self,
        collection_id: i32,
        gift_id: &str,
        add: bool,
        cx: &mut Context<Self>,
    ) {
        let sent = self.live.as_mut().map(|live| {
            live.driver
                .change_gift_collection(collection_id, gift_id, add)
        });
        if let Some(Err(_)) = sent {
            self.note_gift_refused(tr(keys::Q_MONEY_COULD_NOT_CHANGE_THE_COLLECTION));
        }
        cx.notify();
    }

    /// "Delete Gift": tdesktop's confirm box (`AddDeleteGiftMenuButton`).
    pub(super) fn ask_delete_gift(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The alert acts for the account and window it was opened in: after
        // a switch, pressing Delete does nothing.
        let app = self.scoped_app(cx);
        let id = id.to_string();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (app, id) = (app.clone(), id.clone());
            alert
                .title(tr(keys::GIFT_MENU_DELETE))
                .description(tr(keys::GIFT_DELETE_SURE_TEXT))
                .ok_text(tr(keys::BOX_DELETE))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| this.confirm_delete_gift(&id, cx));
                    true
                })
        });
    }

    pub(super) fn confirm_delete_gift(&mut self, id: &str, cx: &mut Context<Self>) {
        // The list moved on (a refresh dropped the gift): there is nothing
        // to delete, and a stale id is never sent.
        let listed = self
            .session()
            .is_some_and(|s| s.payments.hub.received.rows.iter().any(|g| g.id == id));
        if !listed {
            return;
        }
        if let Some(live) = self.live.as_mut() {
            if live.driver.delete_received_gift(id).is_err() {
                self.note_gift_refused(tr(keys::Q_MONEY_DELETE_GIFT_NOT_SENT));
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            // The demo has no connection: answer as the server would.
            session.finish_gift_delete(Some(id.to_string()), None);
        }
        cx.notify();
    }
}
