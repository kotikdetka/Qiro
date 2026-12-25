//! The stage of a Premium feature's preview: the brand gradient with the
//! feature's particles, a phone that plays the promotion clip, and the
//! round buttons on it.
//!
//! Carried over from Telegram Desktop `boxes/premium_preview_box.cpp`
//! (`ChatBackPreview`, `VideoPreview`, `DrawDeviceFrame`; GPL-3.0-or-later,
//! see THIRD_PARTY.md).
#![deny(clippy::indexing_slicing)]

use super::promo::{on_brand, preview_stickers};
use super::promo_particles::{Area, PromoParticles, paint_marks};
use super::*;
use crate::ui::mini_image::mini_image;
use crate::ui::motion;
use crate::ui::premium_preview_state::ClipSlot;
use crate::ui::video_player::{VideoPlayer, video_frame};
use qiro::premium_hub::PremiumFeature;
use qiro::premium_hub::promo::{PremiumAnimation, PromoFeature, animation_for};
use qiro::state::fetch::Fetch;
use std::time::Duration;

/// `premiumPreviewHeight` and `premiumVideoWidth`.
pub(super) const STAGE_H: f32 = 312.;
const CLIP_W: f32 = 182.;
/// The clip's shape before its size is known, and the tallest it gets.
const CLIP_H: f32 = 252.;
const CLIP_MAX: f32 = 296.;
/// The phone round the clip: a black edge in a half-clear one.
const EDGE: f32 = 6.3;
const RIM: f32 = 2.7;
/// Sideways travel of the phone and the text when the page turns.
pub(super) const TURN: f32 = 40.;
pub(super) const TURN_TIME: Duration = Duration::from_millis(200);

/// Whether the phone hangs from the top (`VideoAlignToTop`).
fn hangs(feature: PromoFeature) -> bool {
    matches!(
        feature,
        PromoFeature::Premium(
            PremiumFeature::IncreasedUploadFileSize
                | PremiumFeature::DisabledAds
                | PremiumFeature::CustomEmoji
        )
    )
}

/// The clip's height at the phone's width.
fn clip_height(clip: Option<&PremiumAnimation>) -> f32 {
    let shape = clip.and_then(|clip| match &clip.mini {
        _ if clip.width > 0 && clip.height > 0 => Some((clip.width, clip.height)),
        Some(mini) if mini.width > 0 && mini.height > 0 => Some((mini.width, mini.height)),
        _ => None,
    });
    shape.map_or(CLIP_H, |(w, h)| {
        (CLIP_W * h as f32 / w as f32).clamp(CLIP_W * 0.75, CLIP_MAX)
    })
}

/// The page turning in: `side` is where it comes from (-1 left, 1 right,
/// 0 for a preview just opened, which does not move).
pub(super) fn turning(
    part: &'static str,
    feature: PromoFeature,
    side: f32,
    body: Div,
) -> AnyElement {
    if side == 0. || motion::interface_animations_off() {
        return body.into_any_element();
    }
    body.relative()
        .with_animation(
            ElementId::Name(format!("{part}-{feature:?}").into()),
            Animation::new(TURN_TIME).with_easing(motion::ease_out_circ),
            move |body, shown| body.left(px(side * TURN * (1. - shown))).opacity(shown),
        )
        .into_any_element()
}

impl QiroApp {
    /// A round button on the stage.
    pub(super) fn stage_button(
        id: &'static str,
        icon: IconName,
        label: &'static str,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .absolute()
            .size(px(36.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(on_brand().opacity(0.18)))
            .active(|s| s.bg(on_brand().opacity(0.28)))
            .role(gpui_kit::Role::Button)
            .tab_index(0)
            .aria_label(label)
            .child(Icon::new(icon).size(px(20.)).text_color(on_brand()))
            .on_click(cx.listener(move |this, _, window, cx| run(this, window, cx)))
    }

    /// The gradient, the particles, and the phone (or the stickers, or a
    /// star) of `feature`.
    pub(super) fn preview_stage(&self, feature: PromoFeature, cx: &mut Context<Self>) -> Div {
        let stage = div()
            .relative()
            .w_full()
            .h(px(STAGE_H))
            .flex_none()
            .rounded_t(px(28.))
            .clip_rounded()
            .flex()
            .justify_center()
            .bg(linear_gradient(
                135.,
                linear_color_stop(rgb(0x6b93ff), 0.),
                linear_color_stop(rgb(0xe46ace), 1.),
            ));
        let Some(session) = self.session() else {
            return stage;
        };
        let hub = &session.payments.hub;
        let side = self.premium_preview.turned.get();
        if feature == PromoFeature::Premium(PremiumFeature::UniqueStickers)
            && preview_stickers(hub).next().is_some()
        {
            return stage.items_center().child(turning(
                "stage",
                feature,
                side,
                self.sticker_examples(),
            ));
        }
        let state = hub.premium_state.data();
        let clip = state.and_then(|state| animation_for(&state.animations, feature));
        let player = clip.and_then(|clip| self.preview_player(clip.file_id, cx));
        let failed = self
            .premium_preview
            .slot
            .try_borrow()
            .is_ok_and(|slot| matches!(*slot, ClipSlot::Failed { .. }));
        let coming = match clip {
            Some(clip) => {
                let media = &session.media;
                !failed
                    && !media
                        .downloads
                        .ended_without_file(clip.file_id, &media.files)
            }
            None => matches!(hub.premium_state, Fetch::Loading { .. }),
        };
        if player.is_none() && !coming {
            let icon = if feature == PromoFeature::Gifts {
                IconName::Gift
            } else {
                IconName::StarFill
            };
            let star = div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(icon).size(px(72.)).text_color(on_brand()));
            let room = |w: f32| Area {
                x: (w - 72.) / 2.,
                y: (STAGE_H - 72.) / 2.,
                w: 72.,
                h: 72.,
            };
            return stage
                .child(self.stage_particles(feature, room, None))
                .child(turning("stage", feature, side, star));
        }
        let height = clip_height(clip);
        let top = hangs(feature);
        let room = move |w: f32| Area {
            x: (w - CLIP_W) / 2.,
            y: if top { 0. } else { STAGE_H - height },
            w: CLIP_W,
            h: height,
        };
        let phone = phone(clip, player.as_ref(), height, top);
        let place = div()
            .size_full()
            .flex()
            .justify_center()
            .when(!top, |place| place.items_end())
            .when(top, |place| place.items_start())
            .child(phone);
        stage
            .child(self.stage_particles(feature, room, player))
            .child(turning("stage", feature, side, place))
    }

    /// What drifts behind the phone; `room` is the clip's place on a stage
    /// that wide.
    fn stage_particles(
        &self,
        feature: PromoFeature,
        room: impl Fn(f32) -> Area + 'static,
        player: Option<VideoPlayer>,
    ) -> Canvas<()> {
        let field = self.premium_preview.particles.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let still = motion::interface_animations_off();
                // Shaped in a short borrow, painted after it.
                let marks = {
                    let Ok(mut field) = field.try_borrow_mut() else {
                        return;
                    };
                    let field = match &mut *field {
                        Some(field) if field.feature == feature => field,
                        other => other.insert(PromoParticles::started(feature)),
                    };
                    if let Some(player) = &player {
                        let at = player.transport();
                        if let Some(whole) = at.duration.filter(|whole| *whole > 0.) {
                            field.set_progress((at.position / whole) as f32);
                        }
                    }
                    let wide = f32::from(bounds.size.width);
                    let stage = Area {
                        x: 0.,
                        y: 0.,
                        w: wide,
                        h: f32::from(bounds.size.height),
                    };
                    if still {
                        field.still(stage, room(wide))
                    } else {
                        let now = field.now();
                        field.frame(stage, room(wide), now)
                    }
                };
                paint_marks(marks, bounds.origin, window, cx);
                if !still {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .inset_0()
    }

    /// The stickers preview: examples in a grid.
    fn sticker_examples(&self) -> Div {
        let mut grid = div()
            .flex()
            .flex_wrap()
            .justify_center()
            .content_center()
            .gap_2()
            .px(px(44.))
            .size_full();
        let Some(session) = self.session() else {
            return grid;
        };
        let roots = self.media_display_roots();
        for (i, sticker) in preview_stickers(&session.payments.hub).enumerate() {
            let path = [sticker.display_file_id(), sticker.thumb_file_id]
                .into_iter()
                .flatten()
                .filter_map(|id| session.media.files.get(&id.0)?.usable_path())
                .find_map(|p| sandboxed_display_path(p, &roots));
            let tile = div()
                .id(("premium-sticker", i))
                .size(px(92.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center();
            grid = grid.child(match path {
                Some(path) => tile.child(
                    img(crate::ui::image_budget::sized_media(
                        &path,
                        (px(92.), px(92.)),
                        Some((sticker.width, sticker.height)),
                        crate::ui::image_budget::Fit::Contain,
                    ))
                    .size(px(92.))
                    .object_fit(ObjectFit::Contain),
                ),
                None => tile.child(crate::ui::emoji_sprites::drawn(&sticker.emoji, px(40.))),
            });
        }
        grid
    }
}

/// The phone with the clip in it. While the clip is on its way: its
/// blurred first look with a star that breathes.
fn phone(
    clip: Option<&PremiumAnimation>,
    player: Option<&VideoPlayer>,
    height: f32,
    top: bool,
) -> Div {
    // Square where the stage's edge cuts it.
    let round = |radius: f32| {
        let (upper, lower) = if top { (0., radius) } else { (radius, 0.) };
        Corners {
            top_left: px(upper),
            top_right: px(upper),
            bottom_right: px(lower),
            bottom_left: px(lower),
        }
    };
    let framed = |frame: Div, pad: f32, radius: f32| {
        let corners = round(radius);
        frame
            .flex_none()
            .px(px(pad))
            .when(top, |f| f.pb(px(pad)))
            .when(!top, |f| f.pt(px(pad)))
            .rounded_tl(corners.top_left)
            .rounded_tr(corners.top_right)
            .rounded_bl(corners.bottom_left)
            .rounded_br(corners.bottom_right)
    };
    let shown = player.is_some_and(|player| player.current_picture().is_some());
    let mut screen = div().relative().w(px(CLIP_W)).h(px(height));
    if !shown {
        if let Some(mini) = clip.and_then(|clip| clip.mini.as_ref()) {
            screen = screen.child(
                img(mini_image(mini))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .corner_radii(round(6.)),
            );
        }
        let star = Icon::new(IconName::StarFill)
            .size(px(72.))
            .text_color(on_brand());
        let star = if motion::interface_animations_off() {
            star.into_any_element()
        } else {
            div()
                .child(star)
                .with_animation(
                    "premium-preview-waiting",
                    Animation::new(Duration::from_secs(3)).repeat(),
                    |star, t| star.opacity((1. + (std::f32::consts::TAU * t).cos()) / 2.),
                )
                .into_any_element()
        };
        screen = screen.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(star),
        );
    }
    if let Some(player) = player {
        screen = screen.child(
            div().absolute().inset_0().child(
                video_frame(player)
                    .object_fit(ObjectFit::Cover)
                    .corner_radii(round(6.)),
            ),
        );
    }
    framed(div(), RIM, 26.)
        .bg(gpui_kit::black().opacity(0.5))
        .child(framed(div(), EDGE, 23.).bg(gpui_kit::black()).child(screen))
}
