// The black hole follows mokaGram's `effects/mokagram_black_hole.cpp`
// (GPLv3). mokaGram bends a snapshot of the chat; here the dust of the
// messages is pulled.
//! Clearing a history: a black hole opens out of the top bar, the messages
//! on screen are drawn into it along an arc, and it folds back up.
#![deny(clippy::indexing_slicing)]

use super::*;

/// The hole's radius, and the empty pill it opens from and folds into.
const RADIUS: f32 = 90.;
const PILL: (f32, f32) = (95., 37.);
/// mokaGram's stages, in seconds.
const EMERGE: f32 = 0.5;
const COLLAPSE_AT: f32 = 1.5;
const COLLAPSE: f32 = 0.22;
const SETTLE: f32 = 0.26;
/// Every message's dust together: a full screen of them flies at once.
const MAX_PULLED: f32 = 24_000.;
/// About this many grains per message at most.
const MAX_GRAINS: f32 = 7_000.;
/// A message lets go of its grains from left to right in this long.
pub(super) const SWEEP: f32 = 0.45;
/// Specks of light circling the hole.
const RING_SPECKS: u16 = 72;

/// One grain of a pulled message.
pub(super) struct Grain {
    /// Where it starts (window points) and its size.
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) size: f32,
    /// Seconds after the start that the hole gets hold of it.
    pub(super) release: f32,
    pub(super) color: Hsla,
}

/// How a deleted message goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Leaving {
    /// It crumbles and drifts away.
    Drift,
    /// The black hole takes it.
    Pulled,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

/// The hole at one instant: its box, how open it is and how opaque.
struct Hole {
    center: (f32, f32),
    size: (f32, f32),
    open: f32,
    alpha: f32,
}

/// The hole over `area`: `opened` seconds after the first message went and
/// `closing` seconds after the last one did.
fn hole(area: Bounds<Pixels>, opened: f32, closing: f32) -> Option<Hole> {
    let (width, height) = (area.size.width / px(1.), area.size.height / px(1.));
    let radius = RADIUS.min(width * 0.3).min(height * 0.3);
    let folding = smooth((closing - COLLAPSE_AT) / COLLAPSE);
    let open = smooth(opened / EMERGE) * (1. - folding);
    let settling = (closing - COLLAPSE_AT - COLLAPSE) / SETTLE;
    let alpha = (opened / 0.12).min(1.) * (1. - settling.clamp(0., 1.));
    (alpha > 0. && radius > 0.).then(|| Hole {
        center: (
            (area.left() + area.size.width / 2.) / px(1.),
            area.top() / px(1.) + lerp(PILL.1, (height * 0.4).max(radius * 1.4), open),
        ),
        size: (
            lerp(PILL.0.min(radius * 2.), radius * 2., open),
            lerp(PILL.1.min(radius * 2.), radius * 2., open),
        ),
        open,
        alpha,
    })
}

impl Grain {
    /// Where a grain the hole pulls is, and how opaque: it falls faster the
    /// closer it gets, bending round the centre, and is gone at the edge.
    fn pulled_at(&self, t: f32, center: (f32, f32), radius: f32) -> Option<(f32, f32, f32)> {
        let age = t - self.release;
        if age < 0. {
            return None;
        }
        let (dx, dy) = (self.x - center.0, self.y - center.1);
        let far = dx.hypot(dy);
        let fall = age / (0.55 + 0.35 * (far / 900.).min(1.));
        if fall >= 1. {
            return None;
        }
        let distance = far * (1. - fall.powf(2.6));
        let angle = dy.atan2(dx) + 1.5 * fall * fall;
        // The last stretch before the edge fades into the dark.
        let alpha = ((distance - radius) / (radius * 0.35)).clamp(0., 1.);
        let started_inside = far <= radius * 1.35;
        let alpha = if started_inside { 1. - fall } else { alpha };
        (alpha > 0.).then_some((
            center.0 + angle.cos() * distance,
            center.1 + angle.sin() * distance,
            alpha,
        ))
    }
}

/// How many grains each of `messages` pulled together may have.
pub(super) fn budget(messages: usize) -> f32 {
    (MAX_PULLED / messages.max(1) as f32).clamp(1., MAX_GRAINS)
}

/// Paint the pulled dust and the hole over it.
pub(super) fn paint(area: Bounds<Pixels>, clouds: &[(f32, &[Grain])], window: &mut Window) {
    let times = || clouds.iter().map(|(t, _)| *t);
    let (Some(opened), Some(closing)) = (times().reduce(f32::max), times().reduce(f32::min)) else {
        return;
    };
    let Some(hole) = hole(area, opened, closing) else {
        return;
    };
    let radius = hole.size.0.min(hole.size.1) / 2.;
    for (t, grains) in clouds {
        for grain in grains.iter() {
            if let Some((x, y, alpha)) = grain.pulled_at(*t, hole.center, radius) {
                paint_speck(window, (x, y), grain.size, grain.color, alpha);
            }
        }
    }
    let light = Hsla::from(crate::ui::chat_theme::accent_strong());
    let disc = Bounds::centered_at(
        point(px(hole.center.0), px(hole.center.1)),
        size(px(hole.size.0), px(hole.size.1)),
    );
    let corners = Corners::all(px(radius));
    window.paint_drop_shadows(
        disc,
        corners,
        &[BoxShadow {
            color: light.opacity(0.7 * hole.open * hole.alpha),
            offset: point(px(0.), px(0.)),
            blur_radius: px(radius * 0.6),
            spread_radius: px(radius * 0.08),
            inset: false,
        }],
    );
    window.paint_quad(quad(
        disc,
        corners,
        black().opacity(hole.alpha),
        px(2.5 * hole.open),
        light.opacity(hole.open * hole.alpha),
        BorderStyle::Solid,
    ));
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for _ in 0..RING_SPECKS {
        let orbit = radius * (1.03 + 0.3 * random.next().powi(2));
        let angle = random.next() * std::f32::consts::TAU + opened * (4. + 2. * random.next());
        let at = (
            hole.center.0 + angle.cos() * orbit,
            hole.center.1 + angle.sin() * orbit,
        );
        let side = 1.5 + 1.5 * random.next();
        paint_speck(window, at, side, light, hole.open * hole.alpha);
    }
}

fn paint_speck(window: &mut Window, at: (f32, f32), side: f32, color: Hsla, alpha: f32) {
    window.paint_quad(fill(
        Bounds::new(point(px(at.0), px(at.1)), size(px(side), px(side))),
        color.opacity(color.a * alpha),
    ));
}

impl QiroApp {
    /// The history of `chat_id` is being cleared: once it is, the messages
    /// on screen go into the black hole. `true` as for `begin_vanish`.
    pub(in crate::ui) fn begin_black_hole(&self, chat_id: ChatId, deletion: Deletion) -> bool {
        let Some(history) = self.session().and_then(|s| s.histories.get(&chat_id.0)) else {
            return false;
        };
        let shown: Vec<MessageId> = history
            .messages
            .values()
            .map(|message| message.id)
            .filter(|id| painted_now(ChatMessage::new(chat_id, *id)).is_some())
            .collect();
        self.begin_leaving(chat_id, &shown, deletion, Leaving::Pulled)
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: it brings gpui's `test` macro over the plain one.
    use super::super::DUST_LIFE;
    use super::{COLLAPSE, COLLAPSE_AT, Grain, MAX_PULLED, SWEEP, budget, hole};
    use gpui_kit::{Bounds, Pixels, point, px, size, white};

    fn area() -> Bounds<Pixels> {
        Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.)))
    }

    #[test]
    fn the_hole_opens_holds_and_folds_away_before_the_dust_life_ends() {
        let at = |t| hole(area(), t, t);
        assert!(at(0.05).is_some_and(|h| h.open < 0.1));
        assert!(at(1.).is_some_and(|h| h.open == 1. && h.size == (180., 180.)));
        assert!(at(COLLAPSE_AT + COLLAPSE).is_some_and(|h| h.open < 1e-3));
        assert!(at(DUST_LIFE - 0.01).is_none());
        let empty = Bounds::new(point(px(0.), px(0.)), size(px(0.), px(0.)));
        assert!(hole(empty, 1., 1.).is_none());
    }

    #[test]
    fn pulled_dust_closes_in_and_is_swallowed_before_the_hole_folds() {
        let dust: Vec<Grain> = [(20., 0.), (170., SWEEP / 2.), (320., SWEEP + 0.06)]
            .map(|(x, release)| Grain {
                x,
                y: 560.,
                size: 2.,
                release,
                color: white(),
            })
            .into();
        let center = (400., 240.);
        for grain in &dust {
            assert!(grain.pulled_at(COLLAPSE_AT, center, 90.).is_none());
        }
        let first = dust.first().unwrap();
        let far = |t: f32| {
            let (x, y, _) = first.pulled_at(first.release + t, center, 90.).unwrap();
            (x - center.0).hypot(y - center.1)
        };
        assert!(far(0.) > far(0.2) && far(0.2) > far(0.4));
        assert!(budget(40) * 40. <= MAX_PULLED && budget(0) >= 1.);
    }
}
