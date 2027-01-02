//! The Premium promo page: header, the feature list, plans with prices, the
//! "Doubled limits" page and the subscribe button.
//!
//! tdesktop `settings/settings_premium.cpp`. Subscribing follows
//! `StartPremiumPayment` (`purchase.rs`); the feature previews are in
//! `preview.rs`.

use super::feature_icons::feature_icon;
use super::limit_box::value_text;
use super::*;
use crate::ui::settings_window::rows;
use gpui_kit::assets::IconName;
use qiro::ids::FileId;
use qiro::lang::{keys, tr, tr_with};
use qiro::premium_hub::PremiumFeature;
use qiro::premium_hub::promo::{
    PreviewOpen, PromoFeature, PromoPage, animation_for, button_plan, limit_lines, subscribe_label,
};

/// Text and icons on the promo's gradients. The gradients are fixed brand
/// colours, so the foreground is a fixed white too and never follows a
/// custom theme.
pub(super) fn on_brand() -> Rgba {
    rgb(0xffffff)
}

/// The stickers the stickers preview shows: the one that was clicked
/// first, then the examples.
pub(super) fn preview_stickers(
    hub: &qiro::premium_hub::PremiumHub,
) -> impl Iterator<Item = &qiro::telegram::envelope::StickerItem> {
    let requested = hub.premium_requested();
    requested
        .into_iter()
        .chain(
            hub.premium_stickers
                .data()
                .into_iter()
                .flatten()
                .filter(move |sticker| {
                    requested.is_none_or(|requested| requested.file_id != sticker.file_id)
                }),
        )
        .take(super::preview::STICKER_TILES)
}

/// Priority of the clips no one looks at yet.
const AHEAD: i32 = 8;

/// The `(file id, priority)` pairs the open Premium box needs: every
/// promotion clip once the Premium state is known (the one on show first),
/// so paging never waits, and the example stickers once their answer is in. It is a function of the state alone, with no
/// deadline: an answer that comes late is downloaded when it comes.
pub(super) fn preview_downloads(hub: &qiro::premium_hub::PremiumHub) -> Vec<(i32, i32)> {
    if !hub.premium_open() {
        return Vec::new();
    }
    let shown = match hub.promo_page() {
        PromoPage::Preview { feature, .. } => Some(feature),
        _ => None,
    };
    let animations = hub
        .premium_state
        .data()
        .map_or(&[][..], |state| &state.animations);
    let clip = shown
        .and_then(|feature| animation_for(animations, feature))
        .map(|animation| (animation.file_id, 32));
    let others = animations
        .iter()
        .map(|animation| (animation.file_id, AHEAD))
        .filter(|(id, _)| clip.is_none_or(|(shown, _)| shown != *id));
    let stickers: Vec<(i32, i32)> =
        if shown == Some(PromoFeature::Premium(PremiumFeature::UniqueStickers)) {
            preview_stickers(hub)
                .filter_map(|sticker| sticker.display_file_id())
                .map(|id| (id.0, 16))
                .collect()
        } else {
            Vec::new()
        };
    clip.into_iter().chain(stickers).chain(others).collect()
}

impl QiroApp {
    /// The page the Premium dialog is on.
    pub(super) fn promo_page(&self) -> PromoPage {
        self.session()
            .map(|s| s.payments.hub.promo_page())
            .unwrap_or_default()
    }

    /// Ask for the example stickers; their files are fetched by
    /// [`Self::sync_premium_preview_files`] once the answer is in.
    fn start_sticker_examples(&mut self) {
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.maybe_fetch_premium_stickers();
        }
    }

    /// A Premium sticker was chosen without Premium: show the Premium
    /// stickers preview with that sticker first (tdesktop
    /// `ShowSendPremiumError` → `ShowStickerPreviewBox`).
    pub(in crate::ui) fn show_premium_sticker_preview(
        &mut self,
        sticker: Option<qiro::telegram::envelope::StickerItem>,
        cx: &mut Context<Self>,
    ) {
        self.open_premium_at(PremiumFeature::UniqueStickers, cx);
        if let Some(open) = self.hub_mut().and_then(|hub| hub.premium_box.as_mut()) {
            open.requested = sticker;
        }
    }

    /// Title of the Premium dialog on the current page.
    pub(super) fn promo_title(&self) -> String {
        match self.promo_page() {
            PromoPage::Overview => tr(keys::SCHEDULE_REPEAT_PROMO_LINK).into(),
            PromoPage::Limits => tr(keys::PREMIUM_SUMMARY_SUBTITLE_DOUBLE_LIMITS).into(),
            PromoPage::Preview { feature, .. } => feature.title().into(),
        }
    }

    pub(super) fn set_promo_page(&mut self, page: PromoPage, cx: &mut Context<Self>) {
        // A new page starts without the old clip; a preview asks for its own.
        self.premium_preview.stop();
        self.premium_preview.turned.set(0.);
        if let PromoPage::Preview { feature, .. } = page
            && feature == PromoFeature::Premium(PremiumFeature::UniqueStickers)
        {
            self.start_sticker_examples();
        }
        if let Some(hub) = self.hub_mut() {
            hub.set_promo_page(page);
        }
        cx.notify();
    }

    /// While a preview shows, fetch what it draws that is not on disk:
    /// the promotion clip once the Premium state is known, and the example
    /// stickers once their answer is in. Derived from the state each frame
    /// (a download already asked for or done is skipped), so a slow answer
    /// is picked up whenever it lands. Run at every main frame.
    pub(in crate::ui) fn sync_premium_preview_files(&mut self) {
        let Some(session) = self.session() else {
            return;
        };
        let mut downloads = preview_downloads(&session.payments.hub);
        // The open Stars receipt's gift sticker.
        downloads.extend(
            session
                .payments
                .hub
                .selected_tx()
                .and_then(|tx| tx.gift_sticker.as_ref())
                .and_then(|sticker| sticker.display_file_id())
                .map(|id| (id.0, 16)),
        );
        if let Some(live) = self.live.as_mut() {
            for (id, priority) in downloads {
                let _ = if priority == AHEAD {
                    live.driver.preload_file(FileId(id), priority)
                } else {
                    live.driver.download_file(FileId(id), priority)
                };
            }
        }
    }

    /// The body of the Premium dialog for the current page.
    pub(super) fn premium_promo_body(&self, cx: &mut Context<Self>) -> Div {
        match self.promo_page() {
            PromoPage::Overview => self.promo_overview(cx),
            PromoPage::Limits => self.promo_limits(cx),
            PromoPage::Preview { feature, opened } => self.promo_preview(feature, opened, cx),
        }
    }

    fn promo_overview(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let Some(session) = self.session() else {
            return div();
        };
        let hub = &session.payments.hub;
        let subscribed =
            hub.premium_state.data().is_some_and(|s| s.is_subscribed) || session.my_is_premium();
        let state_text = hub
            .premium_state
            .data()
            .map(|s| s.text.clone())
            .filter(|t| !t.is_empty());
        let mut body = div().flex().flex_col().gap_3();
        let status = hub.premium_status().map(|of| self.status_cover(of, cx));
        body = body.child(status.unwrap_or_else(|| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .pb_2()
                // The turning Premium star with its sparks (`settings_premium.cpp` top bar).
                .child(super::stars_cover::premium_cover_art())
                .when(subscribed, |this| {
                    this.child(
                        div()
                            .text_lg()
                            .font_semibold()
                            .child(tr(keys::PREMIUM_SUMMARY_TITLE_SUBSCRIBED)),
                    )
                })
                .child(div().text_sm().text_color(muted).text_center().child(
                    match (subscribed, state_text) {
                        (true, Some(text)) => text,
                        (true, None) => tr(keys::Q_MONEY_THANK_YOU_FOR_SUBSCRIBING_TO).into(),
                        (false, _) => tr(keys::Q_MONEY_GO_BEYOND_THE_LIMITS_AND).into(),
                    },
                ))
        }));
        if let Some(err) = hub.premium.error() {
            body = body.child(div().text_sm().child(err.to_string()));
        }
        if hub.premium.is_loading() && hub.premium.data().is_none() {
            body = body.child(crate::ui::scroll_load::waiting_block(
                "money-loading-features",
            ));
        }
        if let Some(info) = hub.premium.data() {
            let mut list = rows::card(cx);
            for (index, &feature) in info.features.iter().enumerate() {
                let target = PromoPage::for_feature(feature.into(), PreviewOpen::Overview);
                let row = div()
                    .id(("premium-feature", index))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .py_1p5()
                    .rounded(px(16.))
                    .child(feature_icon(index, info.features.len(), feature))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_sm().font_semibold().child(feature.title()))
                            .child(div().text_xs().text_color(muted).child(feature.about())),
                    )
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(feature.title())
                    .hover(|s| s.bg(fill_muted()))
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .with_size(px(16.))
                            .text_color(muted),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_promo_page(target, cx);
                    }));
                list = list.child(row);
            }
            body = body.child(list);
        }
        if !subscribed {
            body = body.child(self.promo_subscribe(cx));
        }
        body
    }

    /// Plans and the subscribe button (`start_premium_payment`).
    pub(super) fn promo_subscribe(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let Some(session) = self.session() else {
            return div();
        };
        if !session.premium_possible() {
            return div()
                .text_xs()
                .text_color(muted)
                .text_center()
                .child(tr(keys::Q_MONEY_TELEGRAM_PREMIUM_IS_NOT_AVAILABLE));
        }
        let plans = session
            .payments
            .hub
            .premium_state
            .data()
            .map(|s| s.options.clone())
            .unwrap_or_default();
        let mut section = div().flex().flex_col().gap_2().pt_2();
        let chosen = button_plan(&plans).map(|plan| plan.months);
        for plan in &plans {
            let mut row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .px_3()
                .py_1p5()
                .rounded(px(16.))
                .bg(cx.theme().muted)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().text_sm().font_semibold().child(plan.name()))
                        .child(div().text_xs().text_color(muted).child(plan.total_text())),
                );
            let mut price = div().flex().items_center().gap_2();
            if plan.discount_percentage > 0 {
                price = price.child(
                    div()
                        .px_1p5()
                        .rounded_full()
                        .text_xs()
                        .font_semibold()
                        .text_color(on_brand())
                        .bg(cx.theme().primary)
                        .child(format!("-{}%", plan.discount_percentage)),
                );
            }
            price = price.child(div().text_sm().font_medium().child(tr_with(
                keys::PREMIUM_GIFT_PER,
                &[("cost", &(plan.per_month_text()).to_string())],
            )));
            row = row.child(price);
            if Some(plan.months) == chosen {
                row = row.bg(cx.theme().primary.opacity(0.16));
            }
            section = section.child(row);
        }
        section.child(self.subscribe_button(cx))
    }

    /// The button that buys the chosen plan.
    pub(super) fn subscribe_button(&self, cx: &mut Context<Self>) -> Button {
        let plans = self
            .session()
            .and_then(|session| session.payments.hub.premium_state.data())
            .map(|state| state.options.as_slice())
            .unwrap_or_default();
        Button::new("premium-subscribe")
            .label(subscribe_label(plans))
            .primary()
            .h(px(44.))
            .rounded_full()
            .on_click(cx.listener(|this, _, window, cx| {
                this.start_premium_payment(window, cx);
            }))
    }

    /// "Doubled limits": each limit with its free and Premium value.
    fn promo_limits(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let info = self.session().and_then(|s| s.payments.hub.premium.data());
        let mut body = div().flex().flex_col().gap_2().child(
            div()
                .text_sm()
                .text_color(muted)
                .child(tr(keys::Q_MONEY_PREMIUM_ACCOUNTS_GET_HIGHER_LIMITS)),
        );
        for line in limit_lines(info) {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(16.))
                    .bg(cx.theme().muted)
                    .child(div().text_sm().font_semibold().child(line.label))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .child(
                                div()
                                    .text_color(muted)
                                    .child(value_text(line.kind, line.default_value)),
                            )
                            .child(Icon::new(IconName::ArrowRight).with_size(px(12.)))
                            .child(
                                div()
                                    .font_semibold()
                                    .text_color(cx.theme().primary)
                                    .child(value_text(line.kind, line.premium_value)),
                            ),
                    ),
            );
        }
        body
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "promo_tests.rs"]
mod tests;
