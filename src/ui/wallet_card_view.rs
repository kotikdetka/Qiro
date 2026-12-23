//! A profile's TON wallet card, opened from the balance pill (Qiro
//! `wallet/wallet_card_view.cpp`, motion from
//! `wallet/wallet_card_view_motion.cpp`): the window dims, the card slides
//! out of the pill on its side, then turns upright with a small spring
//! while it glides to the middle and grows to full size. The line about
//! the balance fades in above it and, under it, "Open My Wallet" on your
//! own profile or "Send Money" on another's. The card itself is painted in `wallet_card_paint`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::dismiss_layer::DismissLayer;
use super::motion::interface_animations_off;
use super::wallet_card_paint::{CARD_H, CARD_W, Face, Pose, paint_card};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::ton_wallet::WalletSurface;
use std::time::Duration;

/// `walletCardViewSkip`: label to card, card to button.
const SKIP: f32 = 24.;
/// `walletCardViewLabelWidth`.
const LABEL_W: f32 = 188.;
/// Room kept for the two-line label above the card.
const LABEL_H: f32 = 48.;
/// `walletSendButton` height and `walletCardViewButtonOutline`.
const BUTTON_H: f32 = 40.;
const BUTTON_OUTLINE: f32 = 3.;

// The opening, in ms (`wallet_card_view_motion.cpp`).
const SLIDE: f32 = 180.;
const TURN: f32 = 370.;
const TURN_PEAK: f32 = 205.;
const GLIDE: f32 = 205.;
const DIM: f32 = 350.;
const LABEL_DELAY: f32 = 350.;
const LABEL_FADE: f32 = 290.;
const BUTTON_DELAY: f32 = 300.;
const BUTTON_FADE: f32 = 300.;
/// With no pill to come out of, the card just grows in.
const FALLBACK: f32 = 200.;
const FALLBACK_BUTTON_DELAY: f32 = 100.;
const FALLBACK_BUTTON_FADE: f32 = 250.;
const FALLBACK_SCALE: f32 = 0.9;
/// The turn's spring overshoots by this, never growing past the limit.
const OVERSHOOT: f32 = 0.037;
const GROWTH_LIMIT: f32 = 1.02;
/// How much wider the card's free end is than the pill's opening.
const SLOT_FREE_END: f32 = 1.41;
/// The card leaves the pill on its side, turned a quarter left.
const SLOT_ANGLE: f32 = -90.;
/// The whole opening: the label's fade, the last thing to settle.
const OPENING: f32 = LABEL_DELAY + LABEL_FADE;

/// The open card: whose, how much, and the pill it came out of.
pub(super) struct WalletCardView {
    user_id: i64,
    balance_nano: i64,
    /// The balance pill in the window, if it was laid out.
    pill: Option<Bounds<Pixels>>,
    /// Bumped on each open so the animation plays again.
    shown: u64,
    focus: FocusHandle,
}

fn ramp(t: f32, start: f32, duration: f32) -> f32 {
    ((t - start) / duration).clamp(0., 1.)
}

/// `FlightEaseOut`.
fn ease_out(x: f32) -> f32 {
    let left = 1. - x.clamp(0., 1.);
    1. - left * left
}

/// Step response of a damped spring whose first peak is at `TURN_PEAK`
/// and overshoots by `OVERSHOOT` (`Turn`).
fn spring(t: f32) -> f32 {
    let damping = -OVERSHOOT.ln();
    let zeta = damping / (std::f32::consts::PI.powi(2) + damping * damping).sqrt();
    let root = (1. - zeta * zeta).sqrt();
    let w = std::f32::consts::PI / TURN_PEAK;
    1. - (-zeta * w / root * t).exp() * ((w * t).cos() + zeta / root * (w * t).sin())
}

/// `address` in groups of four characters, split over two lines.
fn group_address(address: &str) -> Option<(SharedString, SharedString)> {
    let chars: Vec<char> = address.trim().chars().collect();
    if chars.is_empty() {
        return None;
    }
    let groups: Vec<String> = chars.chunks(4).map(|c| c.iter().collect()).collect();
    let half = groups.len().div_ceil(2);
    let (first, second) = groups.split_at(half);
    Some((first.join(" ").into(), second.join(" ").into()))
}

/// The balance as whole and fraction (`12` and `,5`).
fn balance_parts(nano: i64) -> (SharedString, SharedString) {
    let (whole, fraction) = qiro::ton_wallet::balance_parts(nano);
    (whole.into(), fraction.into())
}

/// The pill the card comes out of (`ComputeSlot`): the card's height
/// fits the pill's opening at the mouth, its bottom edge.
#[derive(Clone, Copy, Debug)]
struct Slot {
    mouth: Point<f32>,
    height: f32,
    scale: f32,
    length: f32,
}

fn slot(pill: Bounds<Pixels>) -> Option<Slot> {
    let (w, h) = (f32::from(pill.size.width), f32::from(pill.size.height));
    let opening = w - h / 2.;
    if opening <= 0. {
        return None;
    }
    let height = opening / CARD_H;
    let scale = height * (1. + SLOT_FREE_END) / 2.;
    Some(Slot {
        mouth: point(f32::from(pill.center().x), f32::from(pill.bottom())),
        height,
        scale,
        length: scale * CARD_W,
    })
}

/// Where the card is at `t` ms, and the line above which it is still
/// inside the pill.
fn card_pose(t: f32, slot: Option<Slot>, rest: Point<f32>) -> (Pose, Option<f32>) {
    let Some(slot) = slot else {
        let grown = ease_out(ramp(t, 0., FALLBACK));
        let scale = FALLBACK_SCALE + (1. - FALLBACK_SCALE) * grown;
        let pose = Pose {
            center: rest,
            angle: 0.,
            along: scale,
            across: scale,
            alpha: grown,
        };
        return (pose, None);
    };
    let spread = SLOT_FREE_END - 1.;
    if t < SLIDE {
        let out = ramp(t, 0., SLIDE);
        let pose = Pose {
            center: point(slot.mouth.x, slot.mouth.y + (out - 0.5) * slot.length),
            angle: SLOT_ANGLE,
            along: slot.scale,
            across: slot.height * (1. + (out - 0.5) * spread),
            alpha: 1.,
        };
        return (pose, Some(slot.mouth.y));
    }
    let since = t - SLIDE;
    if since >= TURN {
        let pose = Pose {
            center: rest,
            angle: 0.,
            along: 1.,
            across: 1.,
            alpha: 1.,
        };
        return (pose, None);
    }
    let turn = spring(since);
    let glide = ease_out(since / GLIDE);
    let out = point(slot.mouth.x, slot.mouth.y + slot.length / 2.);
    let mut scale = slot.scale + (1. - slot.scale) * turn;
    if turn > 1. {
        scale = scale.min(GROWTH_LIMIT);
    }
    let pose = Pose {
        center: point(
            out.x + (rest.x - out.x) * glide,
            out.y + (rest.y - out.y) * glide,
        ),
        angle: SLOT_ANGLE * (1. - turn),
        along: scale,
        across: scale,
        alpha: 1.,
    };
    (pose, None)
}

impl QiroApp {
    /// The balance pill was clicked.
    pub(in crate::ui) fn open_wallet_card(
        &mut self,
        user_id: i64,
        balance_nano: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self
            .payments
            .wallet_card
            .as_ref()
            .map_or(0, |v| v.shown + 1);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.payments.wallet_card = Some(WalletCardView {
            user_id,
            balance_nano,
            pill: self.payments.wallet_pill.get(),
            shown,
            focus,
        });
        cx.notify();
    }

    pub(in crate::ui) fn close_wallet_card(&mut self, cx: &mut Context<Self>) {
        if self.payments.wallet_card.take().is_some() {
            cx.notify();
        }
    }

    pub(in crate::ui) fn wallet_card_overlay(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let view = self.payments.wallet_card.as_ref()?;
        let session = self.session();
        let is_self = session.and_then(|s| s.my_user_id) == Some(view.user_id);
        let name: SharedString = session
            .and_then(|s| s.user(view.user_id))
            .map(|user| user.display_name())
            .unwrap_or_default()
            .into();
        let address = session.and_then(|s| {
            if is_self {
                s.ton_wallet.own.data().map(|w| w.address.as_str())
            } else {
                s.ton_wallet.profile_address(view.user_id)
            }
        });
        let (whole, fraction) = balance_parts(view.balance_nano);
        let amount = format!("{whole}{fraction}");
        // Money goes to a wallet we know the address of.
        let can_send = !is_self
            && session.is_some_and(|s| s.ton_wallet.profile_address(view.user_id).is_some());
        let has_button = is_self || can_send;
        let face = Face {
            name: name.clone(),
            whole,
            fraction,
            address: address.and_then(group_address),
        };
        let label: SharedString = if is_self {
            tr(keys::WALLET_PROFILE_BALANCE_PUBLIC).into()
        } else {
            tr_with(
                keys::WALLET_PROFILE_BALANCE_OWNS,
                &[("name", &name), ("amount", &amount)],
            )
            .into()
        };

        let viewport = window.viewport_size();
        let (win_w, win_h) = (f32::from(viewport.width), f32::from(viewport.height));
        let below = if has_button {
            SKIP + BUTTON_H + BUTTON_OUTLINE
        } else {
            0.
        };
        let column = LABEL_H + SKIP + CARD_H + below;
        let card_top = ((win_h - column) / 2.).max(0.) + LABEL_H + SKIP;
        let rest = point(win_w / 2., card_top + CARD_H / 2.);
        let slot = view.pill.and_then(slot);
        let theme = cx.theme();
        let (scrim, plate, muted, outline) = (
            theme.overlay,
            theme.background.opacity(0.85),
            theme.muted_foreground,
            theme.background,
        );

        // The card is painted at its pose in window coordinates; during
        // the slide what is still inside the pill is cut off.
        let frame = move |t: f32| {
            let (pose, inside) = card_pose(t, slot, rest);
            let face = face.clone();
            canvas(
                |_, _, _| (),
                move |_, (), window, cx| {
                    let cut = inside.map(|top| ContentMask {
                        bounds: Bounds::from_corners(
                            point(px(0.), px(top)),
                            point(px(win_w), px(win_h)),
                        ),
                        rounded: Default::default(),
                    });
                    window.with_content_mask(cut, |window| paint_card(&face, &pose, window, cx));
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };

        let animate = !interface_animations_off() && !cx.reduce_motion();
        let content = div()
            .id("wallet-card-content")
            .absolute()
            .left(px(rest.x - CARD_W / 2.))
            .top(px(card_top - LABEL_H - SKIP))
            .w(px(CARD_W))
            .h(px(column))
            .debug_selector(|| "wallet-card".to_string());
        // `walletCardViewLabel` on its plate (`walletCardViewLabelPlatePadding`).
        let label_el = div()
            .absolute()
            .top_0()
            .left(px((CARD_W - LABEL_W) / 2. - 12.))
            .w(px(LABEL_W + 24.))
            .h(px(LABEL_H))
            .flex()
            .items_end()
            .justify_center()
            .child(
                div()
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(24.))
                    .bg(plate)
                    .text_center()
                    .text_size(px(13.))
                    .text_color(muted)
                    .child(label),
            );
        let button_el = has_button.then(|| {
            div()
                .absolute()
                .top(px(LABEL_H + SKIP + CARD_H + SKIP - BUTTON_OUTLINE))
                .w_full()
                .flex()
                .justify_center()
                .child(
                    div()
                        .p(px(BUTTON_OUTLINE))
                        .rounded_full()
                        .bg(outline)
                        .child(
                            Button::new("wallet-card-open")
                                .label(tr(if is_self {
                                    keys::WALLET_DETAILS_OPEN_WALLET
                                } else {
                                    keys::WALLET_PROFILE_SEND_MONEY
                                }))
                                .when(!is_self, |button| {
                                    button
                                        .icon(Icon::empty().path("icons/ton-gem.svg").size(px(18.)))
                                })
                                .primary()
                                .rounded_full()
                                .h(px(BUTTON_H))
                                .px(px(24.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.close_wallet_card(cx);
                                    if is_self {
                                        this.open_grams(cx);
                                    } else {
                                        this.show_wallet_notice(WalletSurface::SendMoney, cx);
                                    }
                                })),
                        ),
                )
        });
        let layer = DismissLayer::new(
            "wallet-card-layer",
            cx.listener(|this, _, _, cx| this.close_wallet_card(cx)),
        )
        .layer(|layer| {
            layer.track_focus(&view.focus).on_key_down(cx.listener(
                |this, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" {
                        this.close_wallet_card(cx);
                    }
                },
            ))
        });
        let shown = view.shown;
        let body = div().absolute().inset_0();
        let animated: AnyElement = if animate {
            body.with_animation(
                ("wallet-card-open", shown),
                Animation::new(Duration::from_millis(OPENING as u64)),
                move |body, delta| {
                    let t = delta * OPENING;
                    body.bg(scrim.opacity(ramp(t, 0., DIM))).child(frame(t))
                },
            )
            .into_any_element()
        } else {
            body.bg(scrim).child(frame(OPENING)).into_any_element()
        };
        let fade = |id: &'static str, start: f32, length: f32, el: AnyElement| -> AnyElement {
            if animate {
                div()
                    .size_full()
                    .absolute()
                    .child(el)
                    .with_animation(
                        (id, shown),
                        Animation::new(Duration::from_millis((start + length) as u64)),
                        move |el, delta| el.opacity(ramp(delta * (start + length), start, length)),
                    )
                    .into_any_element()
            } else {
                el
            }
        };
        let (button_delay, button_fade) = if slot.is_some() {
            (BUTTON_DELAY, BUTTON_FADE)
        } else {
            (FALLBACK_BUTTON_DELAY, FALLBACK_BUTTON_FADE)
        };
        let content = content
            .child(fade(
                "wallet-card-label",
                LABEL_DELAY,
                LABEL_FADE,
                label_el.into_any_element(),
            ))
            .children(button_el.map(|b| {
                fade(
                    "wallet-card-button",
                    button_delay,
                    button_fade,
                    b.into_any_element(),
                )
            }));
        Some(
            layer
                .decorations([animated])
                .content(content)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui_kit::*` carries gpui's own `test` macro; keep Rust's.
    use std::prelude::v1::test;

    fn pill() -> Bounds<Pixels> {
        Bounds::new(point(px(400.), px(100.)), size(px(120.), px(28.)))
    }

    #[test]
    fn the_card_slides_out_of_the_pill_on_its_side() {
        let slot = slot(pill());
        let rest = point(460., 400.);
        let (start, inside) = card_pose(0., slot, rest);
        assert_eq!(start.angle, SLOT_ANGLE);
        // Half of it still inside the pill, cut at the pill's bottom.
        assert_eq!(inside, Some(128.));
        assert!((start.center.x - 460.).abs() < 1e-3);
        let (end, inside) = card_pose(SLIDE + TURN, slot, rest);
        assert_eq!(inside, None);
        assert_eq!((end.angle, end.along, end.center), (0., 1., rest));
    }

    #[test]
    fn the_turn_springs_a_little_past_upright() {
        let slot = slot(pill());
        let rest = point(460., 400.);
        let angles: Vec<f32> = (SLIDE as i32..(SLIDE + TURN) as i32)
            .map(|ms| card_pose(ms as f32, slot, rest).0.angle)
            .collect();
        let past = angles.iter().copied().fold(f32::MIN, f32::max);
        assert!(past > 0. && past < 90. * OVERSHOOT * 1.5);
        let grown = (SLIDE as i32..(SLIDE + TURN) as i32)
            .map(|ms| card_pose(ms as f32, slot, rest).0.along)
            .fold(0., f32::max);
        assert!(grown <= GROWTH_LIMIT);
    }

    #[test]
    fn with_no_pill_the_card_grows_in_place() {
        let rest = point(300., 200.);
        let (start, inside) = card_pose(0., None, rest);
        assert_eq!(
            (start.alpha, start.along, inside),
            (0., FALLBACK_SCALE, None)
        );
        assert_eq!(card_pose(FALLBACK, None, rest).0.along, 1.);
    }

    #[test]
    fn the_address_reads_in_groups_of_four_on_two_lines() {
        let (first, second) =
            group_address("UQBk3f9aXyZ0abcdEFGHijklMNOPqrstUVWXyz0123456789").unwrap_or_default();
        assert_eq!(first.as_ref(), "UQBk 3f9a XyZ0 abcd EFGH ijkl");
        assert_eq!(second.as_ref(), "MNOP qrst UVWX yz01 2345 6789");
        assert!(group_address("  ").is_none());
    }
}
