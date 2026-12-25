//! The preview of one Premium or Business feature: its promotion clip,
//! paging through the list that holds it, and the buttons of the way it
//! was opened.
//!
//! tdesktop `boxes/premium_preview_box.cpp` (`PreviewBox`).

use super::preview_stage::{STAGE_H, turning};
use super::*;
use crate::ui::premium_preview_state::ClipSlot;
use crate::ui::video_player::{PlayState, Purpose, VideoPlayer};
use gpui_kit::assets::IconName;
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;
use qiro::premium_hub::promo::{PreviewOpen, PromoFeature, PromoPage, preview_order, step_preview};
use qiro::premium_hub::{BusinessFeature, PremiumFeature};

/// Stickers shown in the stickers preview.
pub(super) const STICKER_TILES: usize = 6;

/// The button of a preview opened as a box (tdesktop `ShowPremiumPreviewBox`
/// names the feature for four of them).
fn unlock_label(feature: PromoFeature) -> &'static str {
    tr(match feature {
        PromoFeature::Premium(PremiumFeature::UniqueReactions) => keys::PREMIUM_UNLOCK_REACTIONS,
        PromoFeature::Premium(PremiumFeature::UniqueStickers) => keys::PREMIUM_UNLOCK_STICKERS,
        PromoFeature::Premium(PremiumFeature::CustomEmoji) => keys::PREMIUM_UNLOCK_EMOJI,
        PromoFeature::Premium(PremiumFeature::EmojiStatus) => keys::PREMIUM_UNLOCK_STATUS,
        _ => keys::PREMIUM_MORE_ABOUT,
    })
}

/// The box's bottom button, a pill across the box.
const BOTTOM_BUTTON: f32 = 44.;

type InfoRow = (IconName, qiro::lang::Key, qiro::lang::Key);

/// What a gift can become (tdesktop `AddGiftsInfoRows`).
const GIFT_ROWS: [InfoRow; 3] = [
    (
        IconName::Sparkles,
        keys::GIFT_UPGRADE_UNIQUE_TITLE,
        keys::GIFT_UPGRADE_UNIQUE_ABOUT,
    ),
    (
        IconName::Repeat,
        keys::GIFT_UPGRADE_TRADABLE_TITLE,
        keys::GIFT_UPGRADE_TRADABLE_ABOUT,
    ),
    (
        IconName::Crown,
        keys::GIFT_UPGRADE_WEARABLE_TITLE,
        keys::GIFT_UPGRADE_WEARABLE_ABOUT,
    ),
];

/// What Premium adds to stories (tdesktop `UpgradedStoriesPreviewBox`).
const STORY_ROWS: [InfoRow; 7] = [
    (
        IconName::ArrowUp,
        keys::PREMIUM_STORIES_SUBTITLE_ORDER,
        keys::PREMIUM_STORIES_ABOUT_ORDER,
    ),
    (
        IconName::EyeOff,
        keys::PREMIUM_STORIES_SUBTITLE_STEALTH,
        keys::PREMIUM_STORIES_ABOUT_STEALTH,
    ),
    (
        IconName::Eye,
        keys::PREMIUM_STORIES_SUBTITLE_VIEWS,
        keys::PREMIUM_STORIES_ABOUT_VIEWS,
    ),
    (
        IconName::Clock,
        keys::PREMIUM_STORIES_SUBTITLE_EXPIRATION,
        keys::PREMIUM_STORIES_ABOUT_EXPIRATION,
    ),
    (
        IconName::Download,
        keys::PREMIUM_STORIES_SUBTITLE_DOWNLOAD,
        keys::PREMIUM_STORIES_ABOUT_DOWNLOAD,
    ),
    (
        IconName::FileText,
        keys::PREMIUM_STORIES_SUBTITLE_CAPTION,
        keys::PREMIUM_STORIES_ABOUT_CAPTION,
    ),
    (
        IconName::Link,
        keys::PREMIUM_STORIES_SUBTITLE_LINKS,
        keys::PREMIUM_STORIES_ABOUT_LINKS,
    ),
];

impl QiroApp {
    /// The features the preview of `feature` pages through.
    fn preview_features(&self, feature: PromoFeature) -> Vec<PromoFeature> {
        let Some(hub) = self.session().map(|s| &s.payments.hub) else {
            return vec![feature];
        };
        let premium = hub.premium.data().map_or(&[][..], |i| &i.features[..]);
        let business = hub
            .business_features
            .data()
            .map(Vec::as_slice)
            .unwrap_or(&BusinessFeature::FALLBACK_ORDER);
        preview_order(premium, business, feature)
    }

    /// The muted looping player of the preview clip, opened once the clip
    /// is a local sandboxed file; `None` while it is not, or if it failed
    /// (a clip that cannot be opened is not opened again each frame).
    pub(super) fn preview_player(
        &self,
        file_id: i32,
        cx: &mut Context<Self>,
    ) -> Option<VideoPlayer> {
        // The slot is read and written in short borrows, never across the
        // open; a re-entrant borrow skips this frame.
        if self.premium_preview.slot.try_borrow().ok()?.file_id() != Some(file_id) {
            self.premium_preview.stop();
        }
        let held = self.premium_preview.slot.try_borrow().ok()?.clone();
        match held {
            ClipSlot::Playing { player, .. } => {
                return (player.state() != PlayState::Failed).then_some(player);
            }
            ClipSlot::Failed { .. } => return None,
            ClipSlot::Idle => {}
        }
        let roots = self.media_display_roots();
        let path = self
            .session()?
            .media
            .files
            .get(&file_id)
            .and_then(|file| file.usable_path())
            .and_then(|path| sandboxed_display_path(path, &roots))?;
        let opened = VideoPlayer::open(&path, Purpose::Inline { max_edge: 720 }, None, cx);
        let slot = match opened {
            Ok(video) => {
                video.set_volume(0.0);
                video.set_looping(true);
                video.play();
                video.watch(cx.entity_id());
                ClipSlot::Playing {
                    file_id,
                    player: video,
                }
            }
            Err(_) => ClipSlot::Failed { file_id },
        };
        let shown = match &slot {
            ClipSlot::Playing { player, .. } => Some(player.clone()),
            _ => None,
        };
        *self.premium_preview.slot.try_borrow_mut().ok()? = slot;
        shown
    }

    /// Turns to `to`, which comes in from `side` (-1 left, 1 right).
    fn turn_preview(
        &mut self,
        to: PromoFeature,
        opened: PreviewOpen,
        side: f32,
        cx: &mut Context<Self>,
    ) {
        self.set_promo_page(
            PromoPage::Preview {
                feature: to,
                opened,
            },
            cx,
        );
        self.premium_preview.turned.set(side);
    }

    /// Left and Right turn the preview on top, as its arrows do.
    pub(in crate::ui) fn preview_key(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let step = match keystroke.key.as_str() {
            "left" => -1,
            "right" => 1,
            _ => return,
        };
        if keystroke.modifiers.modified() || window.focused_text_input() {
            return;
        }
        self.in_window_scope(self.window_scope_of(window), cx, |this, cx| {
            let PromoPage::Preview { feature, opened } = this.promo_page() else {
                return;
            };
            if QiroShell::open_dialog_name(this) != Some("PremiumFeatures") {
                return;
            }
            let order = this.preview_features(feature);
            let to = step_preview(&order, feature, step);
            if to != feature {
                this.turn_preview(to, opened, step as f32, cx);
            }
        });
    }

    /// The arrows at the stage's sides; nothing for a lone feature.
    fn preview_arrows(
        &self,
        order: &[PromoFeature],
        feature: PromoFeature,
        opened: PreviewOpen,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if order.len() < 2 {
            return Vec::new();
        }
        let middle = px((STAGE_H - 36.) / 2.);
        let previous = step_preview(order, feature, -1);
        let next = step_preview(order, feature, 1);
        vec![
            Self::stage_button(
                "premium-preview-prev",
                IconName::ChevronLeft,
                tr(keys::Q_MONEY_PREVIOUS),
                cx,
                move |this, _, cx| this.turn_preview(previous, opened, -1., cx),
            )
            .top(middle)
            .left(px(8.))
            .test_support()
            .into_any_element(),
            Self::stage_button(
                "premium-preview-next",
                IconName::ChevronRight,
                tr(keys::CREATE_GROUP_NEXT),
                cx,
                move |this, _, cx| this.turn_preview(next, opened, 1., cx),
            )
            .top(middle)
            .right(px(8.))
            .test_support()
            .into_any_element(),
        ]
    }

    /// A dot for each feature, in the colour of its place on the Premium
    /// gradient when it is the one on show (`CreateSwitch`).
    fn preview_dots(
        &self,
        order: &[PromoFeature],
        feature: PromoFeature,
        opened: PreviewOpen,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if order.len() < 2 {
            return None;
        }
        let at = order.iter().position(|shown| *shown == feature);
        let last = (order.len() - 1) as f32;
        let mut dots = div().flex().flex_wrap().justify_center().px(px(18.));
        for (i, shown) in order.iter().copied().enumerate() {
            let side = if Some(i) < at { -1. } else { 1. };
            let ink = if Some(i) == at {
                stars_cover::mix(0x55A5FF, 0xA767FF, i as f32 / last)
            } else {
                cx.theme().muted_foreground.opacity(0.35)
            };
            dots = dots.child(
                div()
                    .id(("premium-preview-dot", i))
                    .p(px(4.))
                    .cursor_pointer()
                    .role(gpui_kit::Role::Button)
                    .aria_label(shown.title())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if shown != feature {
                            this.turn_preview(shown, opened, side, cx);
                        }
                    }))
                    .child(div().size(px(6.)).rounded_full().bg(ink)),
            );
        }
        Some(dots)
    }

    fn info_rows(list: &[InfoRow], cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let mut rows = div().flex().flex_col().gap_3().w_full();
        for (icon, title, about) in list.iter().cloned() {
            rows = rows.child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .child(
                        Icon::new(icon)
                            .with_size(px(20.))
                            .text_color(cx.theme().primary),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_sm().font_semibold().child(tr(title)))
                            .child(div().text_xs().text_color(muted).child(tr(about))),
                    ),
            );
        }
        rows
    }

    /// Close the Premium dialog from one of its own buttons.
    fn close_premium_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_premium(cx);
        self.close_kit_dialog_if_done(DialogKind::PremiumFeatures, window, cx);
    }

    /// One feature with its promotion clip, paging to the others and the
    /// buttons of the way it was opened.
    pub(super) fn promo_preview(
        &self,
        feature: PromoFeature,
        opened: PreviewOpen,
        cx: &mut Context<Self>,
    ) -> Div {
        let muted = cx.theme().muted_foreground;
        let Some(session) = self.session() else {
            return div();
        };
        let hub = &session.payments.hub;
        let subscribed =
            hub.premium_state.data().is_some_and(|s| s.is_subscribed) || session.my_is_premium();
        let button = |body: Div| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .p(px(18.))
                .child(body)
        };
        if feature == PromoFeature::Premium(PremiumFeature::UpgradedStories) {
            let body = div()
                .flex()
                .flex_col()
                .gap_4()
                .child(Self::info_rows(&STORY_ROWS, cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(tr(keys::PREMIUM_STORIES_ABOUT_MOBILE)),
                );
            return body.children(self.preview_button(feature, opened, subscribed, cx));
        }
        let order = self.preview_features(feature);
        let side = self.premium_preview.turned.get();
        let words = div()
            .flex()
            .flex_col()
            .items_center()
            .px(px(18.))
            .child(
                div()
                    .pt(px(19.))
                    .text_size(px(17.))
                    .font_semibold()
                    .text_center()
                    .child(feature.title()),
            )
            .child(
                div()
                    .py(px(8.))
                    .text_size(px(13.))
                    .text_color(muted)
                    .text_center()
                    .child(feature.about()),
            );
        let mut stage = self
            .preview_stage(feature, cx)
            .children(self.preview_arrows(&order, feature, opened, cx))
            .child(
                Self::stage_button(
                    "premium-preview-x",
                    IconName::Close,
                    tr(keys::CLOSE),
                    cx,
                    |this, window, cx| this.close_premium_dialog(window, cx),
                )
                .top(px(8.))
                .right(px(8.)),
            );
        // Back to the page this preview was opened from.
        if opened == PreviewOpen::Overview {
            stage = stage.child(
                Self::stage_button(
                    "premium-preview-back",
                    IconName::ArrowLeft,
                    tr(keys::CREATE_GROUP_BACK),
                    cx,
                    |this, _, cx| this.set_promo_page(PromoPage::Overview, cx),
                )
                .top(px(8.))
                .left(px(8.)),
            );
        }
        let body = div()
            .flex()
            .flex_col()
            .child(stage)
            .child(turning("words", feature, side, words));
        if feature == PromoFeature::Gifts {
            return body
                .child(
                    div()
                        .px(px(18.))
                        .pt(px(8.))
                        .child(Self::info_rows(&GIFT_ROWS, cx)),
                )
                .child(button(
                    div().child(
                        Button::new("premium-preview-understood")
                            .label(tr(keys::AUCTION_ABOUT_UNDERSTOOD))
                            .primary()
                            .w_full()
                            .h(px(BOTTOM_BUTTON))
                            .rounded_full()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_premium_dialog(window, cx);
                            })),
                    ),
                ));
        }
        body.children(self.preview_dots(&order, feature, opened, cx))
            .children(
                self.preview_button(feature, opened, subscribed, cx)
                    .map(button),
            )
    }

    /// One button that buys, as in Telegram Desktop: the plans are on the
    /// Premium page. Where Premium cannot be bought the page says so.
    fn preview_subscribe(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.session()?.premium_possible() {
            return Some(self.promo_subscribe(cx));
        }
        Some(div().child(self.subscribe_button(cx).w_full()))
    }

    /// The bottom button of the way the preview was opened.
    fn preview_button(
        &self,
        feature: PromoFeature,
        opened: PreviewOpen,
        subscribed: bool,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        match opened {
            PreviewOpen::Box => Some(
                div().child(
                    Button::new("premium-preview-unlock")
                        .label(unlock_label(feature))
                        .primary()
                        .w_full()
                        .h(px(BOTTOM_BUTTON))
                        .rounded_full()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(open) =
                                this.hub_mut().and_then(|hub| hub.premium_box.as_mut())
                            {
                                open.start_ref = feature.start_ref().unwrap_or_default().into();
                            }
                            this.set_promo_page(PromoPage::Overview, cx);
                        })),
                ),
            ),
            PreviewOpen::ToBuy if subscribed => Some(
                div().child(
                    Button::new("premium-preview-close")
                        .label(tr(keys::CLOSE))
                        .primary()
                        .w_full()
                        .h(px(BOTTOM_BUTTON))
                        .rounded_full()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_premium_dialog(window, cx);
                        })),
                ),
            ),
            PreviewOpen::ToBuy => self.preview_subscribe(cx),
            // The header's arrow returns to the overview.
            PreviewOpen::Overview => (!subscribed).then(|| self.preview_subscribe(cx)).flatten(),
        }
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "preview_tests.rs"]
mod tests;
