//! The top of the Stars dialog and of the Premium page as mokaGram draws
//! it (`premium_top_bar.cpp` with `use3dStar`): the 3D star turning in
//! place (`star_model.rs`, `star_motion.rs`) with sparkles drifting out
//! around it. The star can be dragged and springs back, flinging the
//! sparkles. Carried over from Telegram Desktop through mokaGram
//! (GPL-3.0-or-later, see THIRD_PARTY.md).

use super::star_model::{self, Look};
use super::star_motion::{COLOR_STEPS, Motion, Spark, Sparkles};
use gpui_kit::*;
use std::cell::RefCell;
use std::f32::consts::PI;
use std::sync::Arc;
use std::time::Instant;

/// `defaultPremiumCover.starSize` (84Г—81) and `creditsPremiumCover.starTopSkip`.
const STAR_W: f32 = 84.;
const STAR_H: f32 = 81.;
const STAR_TOP: f32 = 39.;
/// The status emoji that stands in for the star.
pub(super) const EMOJI_SIDE: f32 = 112.;
/// The cover's own height; the sparkles fly past it.
const FIELD_H: f32 = STAR_TOP + STAR_H + 24.;
/// On a status page the title follows the emoji at once
/// (`settingsPremiumUserTitlePadding`).
const STATUS_FIELD_H: f32 = STAR_TOP + STAR_H;
/// `kStar3dScale`: the 3D star's widget is twice the star's box.
const STAR_3D_SCALE: f32 = 2.;
/// `kStarParticlesFieldScale`.
const SPARK_FIELD_SCALE: f32 = 3.;
/// Not painted for this long: the cover was closed, and enters anew.
const SHOWN_GAP_MS: f64 = 400.;
/// `kSpriteAlpha`, `kFatness`, `kRoundDp`.
const SPRITE_ALPHA: f32 = 200. / 255.;
const FATNESS: f32 = 0.98;
const ROUND: f32 = 0.8;

/// One cover's star and sparkle colours.
#[derive(Clone, Copy)]
struct CoverLook {
    star: Look,
    spark_from: u32,
    spark_to: u32,
    /// The golden set: a star glyph among the sparkles, sizes 8, 9, 10.
    glyph: bool,
    /// The 3D star itself; a status emoji takes its place.
    shown: bool,
}

/// `premium_top_bar.cpp` `star3dGolden` colours.
const GOLD: CoverLook = CoverLook {
    star: Look {
        grad1: 0xFEC846,
        grad2: 0xEC920A,
        golden: true,
    },
    spark_from: 0xFA5416,
    spark_to: 0xFFC837,
    glyph: true,
    shown: true,
};

/// The Premium star: `ButtonGradientStops` front and middle
/// (`premiumButtonBg1`, `premiumButtonBg2`), sparkles in the middle one.
const PREMIUM: CoverLook = CoverLook {
    star: Look {
        grad1: 0x55A5FF,
        grad2: 0xA767FF,
        golden: false,
    },
    spark_from: 0xA767FF,
    spark_to: 0xA767FF,
    glyph: false,
    shown: true,
};

struct Cover {
    id: &'static str,
    epoch: Instant,
    last_paint: f64,
    motion: Motion,
    sparkles: Sparkles,
    image: Option<Arc<RenderImage>>,
}

thread_local! {
    static COVERS: RefCell<Vec<Cover>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` on the cover `id` (made on first use) at its own clock.
fn with_cover<R>(id: &'static str, glyph: bool, f: impl FnOnce(&mut Cover, f64) -> R) -> Option<R> {
    COVERS.with(|covers| {
        let mut covers = covers.try_borrow_mut().ok()?;
        let index = match covers.iter().position(|c| c.id == id) {
            Some(index) => index,
            None => {
                let epoch = Instant::now();
                let seed = epoch.elapsed().as_nanos() as u64 ^ id.len() as u64;
                covers.push(Cover {
                    id,
                    epoch,
                    last_paint: f64::NEG_INFINITY,
                    motion: Motion::new(0., seed),
                    sparkles: Sparkles::new(0., glyph, seed.rotate_left(17)),
                    image: None,
                });
                covers.len() - 1
            }
        };
        let cover = covers.get_mut(index)?;
        let now = cover.epoch.elapsed().as_secs_f64() * 1000.;
        Some(f(cover, now))
    })
}

pub(super) fn mix(a: u32, b: u32, k: f32) -> Hsla {
    let (a, b) = (rgb(a), rgb(b));
    Rgba {
        r: a.r + (b.r - a.r) * k,
        g: a.g + (b.g - a.g) * k,
        b: a.b + (b.b - a.b) * k,
        a: 1.,
    }
    .into()
}

/// Ten points of a five-point star, `inner` as a share of the outer radius.
fn star_points(center: Point<Pixels>, outer: f32, inner: f32) -> Vec<Point<Pixels>> {
    (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { outer } else { outer * inner };
            let angle = -PI / 2. + i as f32 * PI / 5.;
            point(
                center.x + px(r * angle.cos()),
                center.y + px(r * angle.sin()),
            )
        })
        .collect()
}

/// A star with rounded tips, as Telegram's `settings/star.svg`.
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

/// `StarPath`: a four-armed sparkle `side` across, its arms as thick as
/// the round pen it is stroked with.
// shortcut: no soft blur on the sprite (tdesktop scales it to 0.66 and back), add one if the edges look hard.
fn sparkle(center: Point<Pixels>, side: f32) -> Option<Path> {
    let half = side / 2.;
    let tip = half + ROUND;
    let waist = (half - half * FATNESS) * std::f32::consts::SQRT_2 + ROUND;
    let diagonal = waist / std::f32::consts::SQRT_2;
    let at = |x: f32, y: f32| point(center.x + px(x), center.y + px(y));
    let mut path = PathBuilder::fill();
    path.move_to(at(-tip, 0.));
    path.line_to(at(-diagonal, -diagonal));
    path.line_to(at(0., -tip));
    path.line_to(at(diagonal, -diagonal));
    path.line_to(at(tip, 0.));
    path.line_to(at(diagonal, diagonal));
    path.line_to(at(0., tip));
    path.line_to(at(-diagonal, diagonal));
    path.close();
    path.build().ok()
}

fn paint_spark(center: Point<Pixels>, spark: Spark, look: CoverLook, window: &mut Window) {
    let sizes: [f32; 3] = if look.glyph {
        [8., 9., 10.]
    } else {
        [3., 8., 7.]
    };
    let side = sizes.get(spark.size_index).copied().unwrap_or(7.) * spark.scale;
    let at = point(center.x + px(spark.x), center.y + px(spark.y));
    let t = spark.color_index as f32 / (COLOR_STEPS - 1) as f32;
    let mut color = mix(look.spark_from, look.spark_to, t);
    color.a = SPRITE_ALPHA * spark.alpha;
    let path = if look.glyph && spark.size_index == 0 {
        rounded_star(&star_points(at, side / 2., 0.45), 0.2)
    } else {
        sparkle(at, side)
    };
    if let Some(path) = path {
        window.paint_path(path, color);
    }
}

/// The star's widget box: twice the star's box, on its centre.
fn star_box(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    let center = point(
        bounds.origin.x + bounds.size.width / 2.,
        bounds.origin.y + px(STAR_TOP + STAR_H / 2.),
    );
    let size = size(px(STAR_W * STAR_3D_SCALE), px(STAR_H * STAR_3D_SCALE));
    Bounds::new(center - point(size.width / 2., size.height / 2.), size)
}

fn paint_cover(
    bounds: Bounds<Pixels>,
    hitbox: Hitbox,
    id: &'static str,
    look: CoverLook,
    window: &mut Window,
) {
    let star = star_box(bounds);
    let center = star.center();
    let radius = STAR_W.min(STAR_H) * SPARK_FIELD_SCALE / 2.;
    let Some((pose, sparks)) = with_cover(id, look.glyph, |cover, now| {
        if now - cover.last_paint > SHOWN_GAP_MS {
            // Shown again: enter anew, as `Star::showEvent` does.
            cover.motion = Motion::new(now, cover.motion.pose().yaw.to_bits() as u64 ^ now as u64);
        }
        cover.last_paint = now;
        if let Some(strength) = cover.motion.frame(now) {
            cover.sparkles.fling(strength, now);
        }
        (cover.motion.pose(), cover.sparkles.frame(now, radius))
    }) else {
        return;
    };
    // The sparkles paint under the star.
    for spark in sparks {
        paint_spark(center, spark, look, window);
    }
    if !look.shown {
        window.request_animation_frame();
        return;
    }
    if let Some(model) = star_model::model() {
        let scale = window.scale_factor();
        let (w, h) = (
            (f32::from(star.size.width) * scale).round() as u32,
            (f32::from(star.size.height) * scale).round() as u32,
        );
        let frame = star_model::render(model, w, h, pose, look.star, 1.);
        let image = Arc::new(RenderImage::new(smallvec::SmallVec::from_buf([
            image::Frame::new(frame),
        ])));
        let _ = window.paint_image(star, star, Corners::default(), image.clone(), 0, false);
        let old = with_cover(id, look.glyph, |cover, _| cover.image.replace(image)).flatten();
        if let Some(old) = old {
            crate::ui::image_budget::retire_all([old]);
        }
    }
    // Drag the star round; it springs back when let go.
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
        if phase == DispatchPhase::Bubble
            && event.button == MouseButton::Left
            && hitbox.is_hovered(window)
        {
            let at = (f32::from(event.position.x), f32::from(event.position.y));
            with_cover(id, look.glyph, |cover, _| cover.motion.press(at));
        }
    });
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, _| {
        if phase == DispatchPhase::Bubble {
            let at = (f32::from(event.position.x), f32::from(event.position.y));
            with_cover(id, look.glyph, |cover, _| cover.motion.drag(at));
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, _| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            with_cover(id, look.glyph, |cover, now| {
                if let Some(strength) = cover.motion.release(now) {
                    cover.sparkles.fling(strength, now);
                }
            });
        }
    });
    window.request_animation_frame();
}

/// The golden star of the Stars dialog.
pub(super) fn star_cover_art() -> AnyElement {
    cover_art("stars-cover-art", GOLD, FIELD_H)
}

/// The Premium star at the top of the Premium page.
pub(super) fn premium_cover_art() -> AnyElement {
    cover_art("premium-cover-art", PREMIUM, FIELD_H)
}

/// The same star over someone's name.
pub(super) fn status_star_art() -> AnyElement {
    cover_art("premium-cover-art", PREMIUM, STATUS_FIELD_H)
}

/// Someone's status emoji among the Premium sparkles.
pub(super) fn emoji_cover_art(emoji: ImageSource) -> AnyElement {
    let look = CoverLook {
        shown: false,
        ..PREMIUM
    };
    div()
        .relative()
        .w_full()
        .child(cover_art("premium-status-cover", look, STATUS_FIELD_H))
        .child(
            div()
                .absolute()
                .top(px(STAR_TOP + (STAR_H - EMOJI_SIDE) / 2.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    img(emoji)
                        .size(px(EMOJI_SIDE))
                        .object_fit(ObjectFit::Contain),
                ),
        )
        .into_any_element()
}

/// The cover, as wide as its parent.
fn cover_art(id: &'static str, look: CoverLook, height: f32) -> AnyElement {
    div()
        .w_full()
        .h(px(height))
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(star_box(bounds), HitboxBehavior::Normal),
                move |bounds, hitbox, window, _| paint_cover(bounds, hitbox, id, look, window),
            )
            .size_full(),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui_kit::*` carries gpui's own `test` macro; keep Rust's.
    use std::prelude::v1::test;

    #[test]
    fn sprites_build() {
        let points = star_points(point(px(50.), px(50.)), 40., 0.5);
        assert_eq!(points.len(), 10);
        assert!(rounded_star(&points, 0.2).is_some());
        assert!(sparkle(point(px(50.), px(50.)), 8.).is_some());
    }

    #[test]
    fn star_box_is_twice_the_star_on_its_centre() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(400.), px(FIELD_H)));
        let star = star_box(bounds);
        assert_eq!(star.size.width, px(STAR_W * 2.));
        assert_eq!(star.center().x, px(200.));
        assert_eq!(star.center().y, px(STAR_TOP + STAR_H / 2.));
    }
}
