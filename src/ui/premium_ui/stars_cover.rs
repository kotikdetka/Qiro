//! The top of the Stars dialog as Qiro draws it (`settings_credits.cpp`
//! `setupContent`, `premium_top_bar.cpp` with `use3dStar`, `star3dGolden`):
//! a golden star that sways in place with star sparks flying out of it,
//! the title and the about line under it.
//!
//! Qiro renders a 3D mesh; here the star is a rounded path whose width
//! follows the turn, which reads the same at this size.

use gpui_kit::*;
use std::f32::consts::{PI, TAU};
use std::time::Duration;

// Qiro `premium_top_bar.cpp` golden colours and `premium.style` sizes.
const STAR_LIGHT: u32 = 0xFEC846;
const STAR_DEEP: u32 = 0xEC920A;
const SPARK_DEEP: u32 = 0xFA5416;
const SPARK_LIGHT: u32 = 0xFFC837;
/// `defaultPremiumCover.starSize` (84×81) and `creditsPremiumCover.starTopSkip`.
const STAR_W: f32 = 84.;
const STAR_H: f32 = 81.;
const STAR_TOP: f32 = 39.;
/// The sparks fly in a field 1.6× the star (`kBoundsFactor`), clipped to the cover.
const FIELD_H: f32 = STAR_TOP + STAR_H + 24.;
/// One loop of the sway; every spark lives a whole fraction of it, so the
/// loop has no seam.
const LOOP_MS: u64 = 6000;
const SPARKS: usize = 36;

fn mix(a: u32, b: u32, k: f32) -> Hsla {
    let (a, b) = (rgb(a), rgb(b));
    Rgba {
        r: a.r + (b.r - a.r) * k,
        g: a.g + (b.g - a.g) * k,
        b: a.b + (b.b - a.b) * k,
        a: 1.,
    }
    .into()
}

/// A cheap fixed hash: the same sparks every frame and every run.
fn hash(i: usize, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.
}

/// Ten points of a five-point star, `inner` as a share of the outer radius,
/// squeezed to `width` across.
fn star_points(center: Point<Pixels>, outer: f32, inner: f32, width: f32) -> Vec<Point<Pixels>> {
    (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { outer } else { outer * inner };
            let angle = -PI / 2. + i as f32 * PI / 5.;
            point(
                center.x + px(r * angle.cos() * width),
                center.y + px(r * angle.sin()),
            )
        })
        .collect()
}

/// A star with rounded tips, as Qiro's `star.svg`.
fn rounded_star(points: &[Point<Pixels>], round: f32) -> Option<Path> {
    let n = points.len();
    let lerp = |a: Point<Pixels>, b: Point<Pixels>, t: f32| {
        point(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
    };
    let mut path = PathBuilder::fill();
    for i in 0..n {
        let prev = *points.get((i + n - 1) % n)?;
        let here = *points.get(i)?;
        let next = *points.get((i + 1) % n)?;
        // Outer tips round more than the inner corners.
        let t = if i % 2 == 0 { round } else { round * 0.6 };
        let start = lerp(here, prev, t);
        let end = lerp(here, next, t);
        if i == 0 {
            path.move_to(start);
        } else {
            path.line_to(start);
        }
        path.curve_to(end, here);
    }
    path.close();
    path.build().ok()
}

fn paint_cover(bounds: Bounds<Pixels>, phase: f32, window: &mut Window) {
    let center = point(
        bounds.origin.x + bounds.size.width / 2.,
        bounds.origin.y + px(STAR_TOP + STAR_H * 0.53),
    );
    // Sparks first: they come out from behind the star.
    let reach = STAR_W * 1.6;
    for i in 0..SPARKS {
        // 1, 2 or 3 lives per loop.
        let lives = 1. + (hash(i, 1) * 3.).floor().min(2.);
        let life = (phase * lives + hash(i, 2)).fract();
        let angle = hash(i, 3) * TAU;
        let start = STAR_W * 0.15;
        let dist = start + (reach - start) * life * (0.6 + 0.4 * hash(i, 4));
        let at = point(
            center.x + px(dist * angle.cos()),
            center.y + px(dist * angle.sin() * 0.85),
        );
        // Appear over the first 200 ms of a ~2.5 s life, then fade.
        let alpha = (life / 0.08).min(1.) * (1. - life) * (0.5 + 0.5 * hash(i, 5));
        let size = [3., 8., 7.].get(i % 3).copied().unwrap_or(5.) * (0.5 + 0.5 * hash(i, 6));
        let mut color = mix(SPARK_DEEP, SPARK_LIGHT, hash(i, 7));
        color.a = alpha;
        if let Some(path) = rounded_star(&star_points(at, size / 2., 0.45, 1.), 0.2) {
            window.paint_path(path, color);
        }
    }
    // The star turns a little each way; its face narrows as it turns.
    let turn = 0.32 * (phase * TAU).sin();
    let width = turn.cos();
    let lift = 2. * (phase * TAU * 2.).sin();
    let star_center = point(center.x, center.y + px(lift));
    let points = star_points(star_center, STAR_H * 0.56, 0.52, width * STAR_W / STAR_H);
    if let Some(path) = rounded_star(&points, 0.22) {
        // The light side moves with the turn.
        let angle = 160. + turn * 60.;
        window.paint_path(
            path,
            linear_gradient(
                angle,
                linear_color_stop(rgb(STAR_LIGHT), 0.),
                linear_color_stop(rgb(STAR_DEEP), 1.),
            ),
        );
    }
}

/// The animated star field, `FIELD_H` tall and as wide as its parent.
pub(super) fn star_cover_art() -> AnyElement {
    div()
        .w_full()
        .h(px(FIELD_H))
        .overflow_hidden()
        .with_animation(
            "stars-cover-art",
            Animation::new(Duration::from_millis(LOOP_MS)).repeat(),
            |this, phase| {
                this.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| paint_cover(bounds, phase, window),
                    )
                    .size_full(),
                )
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparks_hash_stays_in_unit_range() {
        for i in 0..SPARKS {
            for salt in 1..8 {
                let v = hash(i, salt);
                assert!((0. ..=1.).contains(&v));
            }
        }
    }

    #[test]
    fn star_has_ten_points_and_rounds() {
        let points = star_points(point(px(50.), px(50.)), 40., 0.5, 1.);
        assert_eq!(points.len(), 10);
        assert!(rounded_star(&points, 0.2).is_some());
    }
}
