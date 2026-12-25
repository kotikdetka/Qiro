//! Opening and closing the Premium dialog: the Premium page, or the
//! preview of one feature (tdesktop `Settings::ShowPremium`,
//! `ShowPremiumPreviewBox`, `ShowPremiumPreviewToBuy`).

use super::*;
use crate::ui::status_note::StatusNote;
use qiro::premium_hub::PremiumFeature;
use qiro::premium_hub::promo::{PreviewOpen, PromoFeature, PromoPage};

/// The pages the overview leads to have an arrow back to it.
fn promo_page_has_back(app: &QiroApp) -> bool {
    app.session().is_some_and(|session| {
        matches!(
            session.payments.hub.promo_page(),
            PromoPage::Limits
                | PromoPage::Preview {
                    opened: PreviewOpen::Overview,
                    ..
                }
        )
    })
}

impl QiroApp {
    /// Whether the page on show is a preview with a stage.
    fn promo_on_stage(&self) -> bool {
        matches!(
            self.promo_page(),
            PromoPage::Preview { feature, .. }
                if feature != PromoFeature::Premium(PremiumFeature::UpgradedStories)
        )
    }

    /// The Premium page (tdesktop `Settings::ShowPremium` with no ref).
    pub(in crate::ui) fn open_premium(&mut self, cx: &mut Context<Self>) {
        self.open_premium_from("", cx);
    }

    /// The Premium page; its subscribe button sends `start_ref` to the
    /// Premium bot (tdesktop `Settings::ShowPremium(controller, ref)`).
    pub(in crate::ui) fn open_premium_from(&mut self, start_ref: &str, cx: &mut Context<Self>) {
        self.open_premium_on(PromoPage::Overview, start_ref, cx);
    }

    /// The preview of `feature` with one button to the Premium page
    /// (tdesktop `ShowPremiumPreviewBox`).
    pub(in crate::ui) fn open_premium_at(
        &mut self,
        feature: impl Into<PromoFeature>,
        cx: &mut Context<Self>,
    ) {
        let page = PromoPage::for_feature(feature.into(), PreviewOpen::Box);
        self.open_premium_on(page, "", cx);
    }

    /// The preview of `feature` with the plans and Subscribe (tdesktop
    /// `ShowPremiumPreviewToBuy`).
    pub(in crate::ui) fn open_premium_to_buy(
        &mut self,
        feature: impl Into<PromoFeature>,
        cx: &mut Context<Self>,
    ) {
        let page = PromoPage::for_feature(feature.into(), PreviewOpen::ToBuy);
        self.open_premium_on(page, "", cx);
    }

    fn open_premium_on(&mut self, page: PromoPage, start_ref: &str, cx: &mut Context<Self>) {
        if let Some(hub) = self.hub_mut() {
            hub.open_premium_box(PromoPage::default(), start_ref);
        }
        // Opened anew: from the top, not where the last one was left.
        self.payments.premium_scroll = ScrollHandle::new();
        self.open_box(DialogKind::PremiumFeatures);
        let sent = self.live.as_mut().map(|live| {
            // The subscribe button needs `premium_bot_username` / `premium_invoice_slug`.
            let _ = live.driver.ensure_earn_app_config();
            if matches!(
                page,
                PromoPage::Preview {
                    feature: PromoFeature::Business(_),
                    ..
                }
            ) {
                let _ = live.driver.maybe_fetch_business_features();
            }
            live.driver.maybe_fetch_premium()
        });
        if let Some(Err(_)) = sent {
            self.set_note(StatusNote::error(tr(keys::Q_NOTES_COULDNT_LOAD_PREMIUM)));
        }
        self.set_promo_page(page, cx);
    }

    /// Open the preview the reducer asked for (a refused "Hide ads"), in
    /// the window showing the ad's chat: that window's frame runs it
    /// (`per_window_upkeep`), so it opens while the main window is
    /// minimized too.
    pub(in crate::ui) fn pump_promo_request(&mut self, cx: &mut Context<Self>) {
        let here = self.windows.scope;
        let Some(request) = self
            .hub_mut()
            .and_then(|hub| hub.promo_request)
            .filter(|request| self.window_showing(request.chat_id) == here)
        else {
            return;
        };
        if let Some(hub) = self.hub_mut() {
            hub.promo_request = None;
        }
        self.open_premium_at(request.feature, cx);
    }

    /// The account on screen goes: a preview asked for and not yet opened
    /// was for its chat's window and goes with it (it would open unprompted
    /// when the account comes back).
    pub(in crate::ui) fn drop_promo_request(&mut self) {
        if let Some(hub) = self.hub_mut() {
            hub.promo_request = None;
        }
    }

    pub(in crate::ui) fn close_premium(&mut self, cx: &mut Context<Self>) {
        self.premium_preview.stop();
        if let Some(hub) = self.hub_mut() {
            hub.close_premium_box();
        }
        cx.notify();
    }

    pub(in crate::ui) fn build_premium_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::PremiumFeatures, |this, _, cx| {
                this.close_premium(cx);
            });
        app.update(cx, |this, cx| {
            let overview = this.promo_page() == PromoPage::Overview;
            let status = this
                .session()
                .is_some_and(|session| session.payments.hub.premium_status().is_some());
            let dialog = dialog.overlay(true);
            // A preview starts with its stage, edge to edge, which holds the
            // round buttons (`preview_stage.rs`).
            let staged = this.promo_on_stage();
            let dialog = if staged {
                dialog
                    .accessible_name(this.promo_title())
                    .close_button(false)
                    .p_0()
            } else if overview && status {
                dialog.title(this.status_dialog_title())
            } else {
                dialog.title(crate::ui::shell::dialog_title(this.promo_title()))
            };
            if this.session().is_none() {
                return dialog.on_close(on_close);
            }
            let body = this.premium_promo_body(cx);
            dialog
                .content(crate::ui::shell::scrollable_dialog_content_tracked(
                    // Back from a feature returns to the same place.
                    overview.then(|| this.payments.premium_scroll.clone()),
                    {
                        let body = Rc::new(std::cell::Cell::new(Some(body.into_any_element())));
                        move |content, _, _| {
                            let body = body.take().unwrap_or_else(|| div().into_any_element());
                            content.child(body)
                        }
                    },
                ))
                .when(!staged && promo_page_has_back(this), |dialog| {
                    dialog.on_back(cx.listener(|this, _, _, cx| {
                        this.set_promo_page(PromoPage::Overview, cx);
                    }))
                })
                .on_close(on_close)
        })
    }
}
