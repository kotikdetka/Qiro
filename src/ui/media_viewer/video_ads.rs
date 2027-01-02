//! The ad over a channel's playing video: its card above the controller
//! (Telegram Desktop `Media::View::PlaybackSponsored`).
#![deny(clippy::indexing_slicing)]

use super::layer::ViewerGeometry;
use super::*;
use crate::ui::chat_theme::accent_strong;
use crate::ui::glass::{GlassRole, GlassSurface as _};
use crate::ui::search_ui::AdMenu;
use crate::ui::sponsored_about::SponsoredAbout;
use crate::ui::video_player::controls::panel_background;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::progress::ProgressCircle;
use qiro::lang::{keys, tr};
use qiro::state::ReportedAd;
use qiro::video_ads::VideoAd;
use std::time::Instant;

/// Between the card and what is under it.
const CARD_GAP: f32 = 16.0;
const PHOTO: f32 = 48.0;
/// The close button's column.
const CLOSE_LANE: f32 = 64.0;
const FADE: Duration = Duration::from_millis(200);

/// The ad's card in this window's viewer.
#[derive(Default)]
pub(in crate::ui) struct ViewerAd {
    /// The last tick: the ads' clock runs by the time between two.
    ticked_at: Option<Instant>,
    /// Its menu is open, which holds the clock.
    menu_open: bool,
    card: AdCard,
}

#[derive(Default)]
enum AdCard {
    #[default]
    None,
    Shown {
        unique_id: i64,
    },
    /// Fading out; the task takes it away.
    Leaving {
        ad: Box<VideoAd>,
        shown_ms: i64,
        _end: Task<()>,
    },
}

impl QiroApp {
    /// The viewer's video starts: its channel's ads go on or are asked for.
    pub(super) fn start_video_ads(&mut self, item: &MediaViewerItem) {
        self.viewer.extra.video_ad = ViewerAd::default();
        if let Some(live) = self.live.as_mut() {
            // Without an answer the video plays without ads.
            let _ = live.driver.video_ads_start(item.chat_id, item.message_id);
        }
    }

    pub(super) fn viewer_ad_chat(&self) -> Option<ChatId> {
        let item = self.viewer.state.current()?;
        (!item.loops()).then_some(item.chat_id)
    }

    /// The viewer's player tick: runs the clock while the video plays and
    /// brings the card in step with it.
    pub(super) fn tick_video_ad(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let last = self.viewer.extra.video_ad.ticked_at.replace(now);
        let Some(chat_id) = self.viewer_ad_chat() else {
            return;
        };
        let runs = self.viewer_video_playing() && !self.viewer.extra.video_ad.menu_open;
        let before = self.shown_video_ad(chat_id);
        if let Some(last) = last.filter(|_| runs)
            && let Some(session) = self.session_mut()
        {
            let ms = i64::try_from(now.saturating_duration_since(last).as_millis());
            session.video_ads_played(chat_id, ms.unwrap_or(0));
        }
        self.sync_video_ad(chat_id, before, cx);
    }

    /// Hiding ads in Qiro settings takes the one on screen away too.
    fn shown_video_ad(&self, chat_id: ChatId) -> Option<(VideoAd, i64)> {
        if qiro::extras::hides_sponsored() {
            return None;
        }
        self.session()?
            .video_ad(chat_id)
            .map(|shown| (shown.ad.clone(), shown.shown_ms))
    }

    /// Puts the card of the ad due now, or fades out the one that ended
    /// (`before`: what showed until now).
    pub(super) fn sync_video_ad(
        &mut self,
        chat_id: ChatId,
        before: Option<(VideoAd, i64)>,
        cx: &mut Context<Self>,
    ) {
        let due = self.shown_video_ad(chat_id);
        let due_id = due.as_ref().map(|(ad, _)| ad.unique_id);
        let card_id = match &self.viewer.extra.video_ad.card {
            AdCard::Shown { unique_id } => Some(*unique_id),
            AdCard::None | AdCard::Leaving { .. } => None,
        };
        if due_id == card_id {
            if due_id.is_some() {
                self.notify_viewer_panel(cx);
            }
            return;
        }
        let card = match (due, before) {
            (Some((ad, _)), _) => {
                if let Some(live) = self.live.as_mut() {
                    let _ = live.driver.view_video_ad(ad.unique_id);
                    if let Some(size) = ad.sponsor.photo.as_ref().and_then(|p| p.thumb_size()) {
                        let _ = live.driver.download_thumbnails(&[size.file_id]);
                    }
                }
                AdCard::Shown {
                    unique_id: ad.unique_id,
                }
            }
            (None, Some((ad, shown_ms))) if card_id == Some(ad.unique_id) => AdCard::Leaving {
                ad: Box::new(ad),
                shown_ms,
                _end: self.spawn_scoped(cx, async move |this, cx| {
                    cx.background_executor().timer(FADE).await;
                    let _ = this.update(cx, |this, cx| {
                        let left = std::mem::take(&mut this.viewer.extra.video_ad.card);
                        // This is the card's own task: let it finish.
                        match left {
                            AdCard::Leaving { _end, .. } => _end.detach(),
                            other => this.viewer.extra.video_ad.card = other,
                        }
                        this.notify_viewer_panel(cx);
                    });
                }),
            },
            (None, _) => AdCard::None,
        };
        self.viewer.extra.video_ad.menu_open = false;
        self.viewer.extra.video_ad.card = card;
        self.notify_viewer_panel(cx);
    }

    /// The cross: the ad goes once it may, before that it shows what
    /// Premium gives.
    fn close_video_ad(&mut self, unique_id: i64, cx: &mut Context<Self>) {
        let Some(chat_id) = self.viewer_ad_chat() else {
            return;
        };
        let before = self.shown_video_ad(chat_id);
        let Some(closes_in) = self
            .session()
            .and_then(|session| session.video_ad(chat_id))
            .map(|shown| shown.closes_in_ms())
        else {
            return;
        };
        if closes_in > 0 {
            self.open_premium_at(qiro::premium_hub::PremiumFeature::DisabledAds, cx);
            return;
        }
        if let Some(session) = self.session_mut() {
            session.end_video_ad(chat_id, unique_id);
        }
        self.sync_video_ad(chat_id, before, cx);
    }

    /// The card over the video, above the controller; lower once the
    /// controls are gone.
    pub(super) fn viewer_video_ad(
        &mut self,
        geometry: &ViewerGeometry,
        controls_hidden: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let chat_id = self.viewer_ad_chat()?;
        let (ad, shown_ms, leaving) = match &self.viewer.extra.video_ad.card {
            AdCard::None => return None,
            AdCard::Shown { unique_id } => {
                let (ad, shown_ms) = self
                    .shown_video_ad(chat_id)
                    .filter(|(ad, _)| ad.unique_id == *unique_id)?;
                (ad, shown_ms, false)
            }
            AdCard::Leaving { ad, shown_ms, .. } => (ad.as_ref().clone(), *shown_ms, true),
        };
        let unique_id = ad.unique_id;
        let home = geometry.controller.home;
        let (dx, dy) = self.viewer_controller_offset(geometry.controller);
        let caption = geometry.caption.map_or(0.0, |caption| {
            caption.plate_h + super::geometry::CAPTION_GAP
        });
        let gap = if controls_hidden { 0.0 } else { CARD_GAP };
        let bottom = window.viewport_size().height - px(home.y + dy - caption - gap);
        let closes_in = qiro::video_ads::ShownVideoAd { ad: &ad, shown_ms }.closes_in_ms();
        let photo = ad
            .sponsor
            .photo
            .as_ref()
            .and_then(|photo| photo.thumb_size())
            .map(|size| self.video_ad_photo(size.file_id, cx));
        let url = ad.sponsor.url.clone();
        let card = div()
            .id(("video-ad", unique_id as u64))
            .debug_selector(|| "video-ad".into())
            .role(gpui_kit::Role::Link)
            .aria_label(ad.title.clone())
            .occlude()
            .on_mouse_move(Self::over_controls_listener(cx))
            .absolute()
            .left(px(home.x + dx))
            .bottom(bottom)
            .w(px(home.w))
            .flex()
            .items_center()
            .gap(px(12.))
            .pl(px(12.))
            .py(px(8.))
            .rounded(cx.theme().radius_lg)
            .glass_or(GlassRole::MediaText, cx, |card| card.bg(panel_background()))
            .text_color(gpui_kit::white())
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(live) = this.live.as_mut() {
                    let _ = live.driver.click_video_ad(unique_id);
                }
                this.open_link(&url, cx);
            }))
            .children(photo)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .text_size(px(13.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_semibold()
                                    .child(ad.title.clone()),
                            )
                            .child(self.video_ad_menu(&ad, chat_id, cx)),
                    )
                    .child(ad.text.clone()),
            )
            .child(self.video_ad_close(&ad, closes_in, cx));
        Some(
            card.with_animation(
                (
                    "video-ad-fade",
                    (unique_id as u64) << 1 | u64::from(leaving),
                ),
                Animation::new(FADE),
                move |card, t| {
                    let t = if still_frame() { 1.0 } else { t };
                    card.opacity(if leaving { 1.0 - t } else { t })
                },
            )
            .into_any_element(),
        )
    }

    fn video_ad_photo(&self, file_id: FileId, cx: &App) -> AnyElement {
        let path = self.session().and_then(|session| {
            let path = session.media.files.get(&file_id.0)?.usable_path()?;
            sandboxed_display_path(path, &self.media_display_roots())
        });
        let round = div()
            .flex_none()
            .size(px(PHOTO))
            .rounded_full()
            .overflow_hidden();
        match path {
            Some(path) => round
                .child(
                    img(path)
                        .size_full()
                        .rounded_full()
                        .object_fit(ObjectFit::Cover),
                )
                .into_any_element(),
            None => round.bg(cx.theme().skeleton).into_any_element(),
        }
    }

    /// "Ad ⋮" after the title.
    fn video_ad_menu(
        &self,
        ad: &VideoAd,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let owner = self.scoped_app(cx);
        let holder = owner.clone();
        let ad = ad.clone();
        let tint = Hsla::from(accent_strong());
        div()
            .id("video-ad-menu-box")
            .flex_none()
            // The button's press is not the card's.
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                Button::new("video-ad-menu")
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .color(tint.opacity(0.1))
                            .foreground(tint)
                            .hover(tint.opacity(0.15))
                            .active(tint.opacity(0.15)),
                    )
                    .label(tr(keys::SEARCH_SPONSORED_BUTTON))
                    .xsmall()
                    .h(px(18.))
                    .rounded_full()
                    .accessibility_label(tr(keys::Q_OPS_AD_OPTIONS))
                    .dropdown_menu(move |menu, window, cx| {
                        AdMenu {
                            about: SponsoredAbout::for_video(&ad),
                            chat_id,
                            report: ad.can_be_reported.then_some(ReportedAd::Video {
                                chat_id,
                                unique_id: ad.unique_id,
                            }),
                        }
                        .fill(&owner, menu, window, cx)
                    })
                    .on_open_change(move |open, _, cx| {
                        let open = *open;
                        let _ = holder.update(cx, |this, _| {
                            this.viewer.extra.video_ad.menu_open = open;
                        });
                    }),
            )
    }

    /// The cross; until the ad may be closed, the seconds left in a ring
    /// with a small cross at its corner.
    fn video_ad_close(
        &self,
        ad: &VideoAd,
        closes_in_ms: i64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let unique_id = ad.unique_id;
        let cross = |size: f32| {
            Icon::new(IconName::Close)
                .size(px(size))
                .text_color(gpui_kit::white())
        };
        let total = (1000 * i64::from(ad.min_secs)).max(1);
        let face = if closes_in_ms > 0 {
            let seconds = (closes_in_ms + 999) / 1000;
            div()
                .relative()
                .child(
                    ProgressCircle::new("video-ad-countdown")
                        .value(closes_in_ms as f32 / total as f32 * 100.)
                        .color(gpui_kit::white())
                        .size(px(24.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_bold()
                                .child(seconds.to_string()),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(-6.))
                        .right(px(-6.))
                        .child(cross(8.)),
                )
                .into_any_element()
        } else {
            cross(14.).into_any_element()
        };
        div()
            .flex_none()
            .w(px(CLOSE_LANE))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("video-ad-close")
                    .debug_selector(|| "video-ad-close".into())
                    .size(px(36.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .hover(|style| style.bg(gpui_kit::white().opacity(0.1)))
                    .role(gpui_kit::Role::Button)
                    .aria_label(tr(keys::CLOSE))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.close_video_ad(unique_id, cx);
                    }))
                    .child(face),
            )
    }
}
