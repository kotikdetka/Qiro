//! The code on the card, one frame at a time (tdesktop
//! `peer_qr_surface.cpp`): it blooms from the middle, a new link sweeps up
//! through the old one in dust, and the plane rolls in its disc. The math
//! is [`qiro::peer_qr::motion`]; here it is only painted.
#![deny(clippy::indexing_slicing)]

use super::card::hsla;
use super::qr_path::{LOGO, PLANE_SVG, QrGrid};
use gpui_kit::*;
use qiro::peer_qr::color::Rgb;
use qiro::peer_qr::motion::{
    BLOOM_MS, DUST_PER_MODULE, PLANE_ANCHOR, PLANE_AXIS_ANGLE, PLANE_CENTER, Plane, STREAK_ALPHA,
    STREAK_WIDTH, SWAP_DELAY_MS, SWAP_MS, bloom_value, dust_age, ease_out_cubic, speck, streaks,
    swap_travel,
};
use std::sync::Arc;
use std::time::Instant;

/// The plane is rasterized once at this side and drawn scaled.
const PLANE_SIDE: f32 = 40.;

/// Milliseconds from `since` to `now`.
pub(super) fn millis(since: Instant, now: Instant) -> f64 {
    now.saturating_duration_since(since).as_secs_f64() * 1000.
}

/// What the shown code took the place of.
pub(super) enum Before {
    Nothing,
    /// The same link in another ink.
    Ink(Arc<RenderImage>),
    /// Another link.
    Link(Arc<RenderImage>, Arc<QrGrid>),
}

/// A made code and when it came up.
pub(super) struct Code {
    pub(super) image: Arc<RenderImage>,
    pub(super) grid: Arc<QrGrid>,
    pub(super) shown: Instant,
    /// When the box got its first code: the bloom and the plane start.
    pub(super) began: Instant,
    pub(super) before: Before,
}

enum Stage {
    /// Growing out of the middle; the share of the way.
    Bloom(f64),
    /// The new link sweeping up; milliseconds, negative while it waits.
    Swap(Arc<RenderImage>, Arc<QrGrid>, f64),
    /// The new ink over the old one, this far in.
    Recolor(Arc<RenderImage>, f64),
    Still,
}

/// One frame of the code.
pub(super) struct CodeFrame {
    image: Arc<RenderImage>,
    grid: Arc<QrGrid>,
    stage: Stage,
    plane: Plane,
    ink: Rgb,
}

impl CodeFrame {
    /// `ink` is the color of the disc now, `blend` how far a change of
    /// colors is.
    pub(super) fn new(code: Code, ink: Rgb, blend: f64, now: Instant, animate: bool) -> Self {
        let swapping = millis(code.shown, now) - SWAP_DELAY_MS;
        let bloom = millis(code.began, now) / BLOOM_MS;
        let stage = match code.before {
            _ if !animate => Stage::Still,
            Before::Link(image, grid) if swapping < SWAP_MS => Stage::Swap(image, grid, swapping),
            Before::Link(..) => Stage::Still,
            Before::Ink(image) if blend < 1. => Stage::Recolor(image, blend),
            _ if bloom < 1. => Stage::Bloom(bloom),
            _ => Stage::Still,
        };
        Self {
            image: code.image,
            grid: code.grid,
            stage,
            plane: if animate {
                Plane::at(millis(code.began, now))
            } else {
                Plane::STILL
            },
            ink,
        }
    }

    /// Milliseconds since the new link set off, for the card's bounce.
    pub(super) fn swap_elapsed(&self) -> Option<f64> {
        match self.stage {
            Stage::Swap(_, _, elapsed) => Some(elapsed),
            _ => None,
        }
    }
}

/// The frame as a canvas filling its parent.
pub(super) fn code_canvas(frame: CodeFrame) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            match &frame.stage {
                Stage::Bloom(bloom) => paint_bloom(bounds, &frame, *bloom, window),
                Stage::Swap(image, grid, elapsed) => {
                    paint_swap(bounds, &frame, image, grid, *elapsed, window);
                }
                Stage::Recolor(old, blend) => {
                    paint_whole(bounds, old, window);
                    window.with_element_opacity(Some(*blend as f32), |window| {
                        paint_whole(bounds, &frame.image, window);
                    });
                }
                Stage::Still => paint_whole(bounds, &frame.image, window),
            }
            paint_logo(bounds, &frame, window, cx);
        },
    )
    .size_full()
}

fn paint_whole(bounds: Bounds<Pixels>, image: &Arc<RenderImage>, window: &mut Window) {
    let _ = window.paint_image(bounds, bounds, Corners::default(), image.clone(), 0, false);
}

/// `image` over `bounds`, only where `part` is.
fn paint_part(
    bounds: Bounds<Pixels>,
    part: Bounds<Pixels>,
    image: &Arc<RenderImage>,
    window: &mut Window,
) {
    let mask = ContentMask {
        bounds: part,
        ..Default::default()
    };
    window.with_content_mask(Some(mask), |window| paint_whole(bounds, image, window));
}

fn paint_dot(middle: Point<Pixels>, radius: Pixels, color: Hsla, window: &mut Window) {
    let bounds = Bounds::centered_at(middle, size(radius * 2., radius * 2.));
    window.paint_quad(fill(bounds, color).corner_radii(radius));
}

/// The middle's modules are done and show the final picture; around them
/// each grows as a dot.
fn paint_bloom(bounds: Bounds<Pixels>, frame: &CodeFrame, bloom: f64, window: &mut Window) {
    let count = frame.grid.size;
    let cell = bounds.size.width / count as f32;
    let ink = hsla(frame.ink);
    for row in 0..count {
        let top = bounds.top() + cell * row as f32;
        let done = |column: usize| bloom_value(count, column, row, bloom) >= 1.;
        // The finished modules of a row are one run around the middle.
        if let Some(from) = (0..count).find(|column| done(*column)) {
            let run = Bounds::new(
                point(bounds.left() + cell * from as f32, top),
                size(cell * (count - 2 * from) as f32, cell),
            );
            paint_part(bounds, run, &frame.image, window);
        }
        for column in 0..count {
            let value = bloom_value(count, column, row, bloom);
            if value <= 0. || value >= 1. || !frame.grid.dark(column, row) {
                continue;
            }
            let middle = point(
                bounds.left() + cell * (column as f32 + 0.5),
                top + cell * 0.5,
            );
            let radius = cell * (ease_out_cubic(value) / 2.) as f32;
            paint_dot(middle, radius, ink, window);
        }
    }
}

/// The old link above the front, the new one under it, and the old
/// modules turning to dust as the front passes.
fn paint_swap(
    bounds: Bounds<Pixels>,
    frame: &CodeFrame,
    old: &Arc<RenderImage>,
    grid: &QrGrid,
    elapsed: f64,
    window: &mut Window,
) {
    let front = bounds.size.height * (1. - swap_travel(elapsed)) as f32;
    let above = Bounds::new(bounds.origin, size(bounds.size.width, front));
    let below = Bounds::from_corners(
        point(bounds.left(), bounds.top() + front),
        bounds.bottom_right(),
    );
    paint_part(bounds, above, old, window);
    paint_part(bounds, below, &frame.image, window);
    let count = grid.size;
    let cell = bounds.size.width / count as f32;
    for row in 0..count {
        let Some(age) = dust_age(count, row, elapsed) else {
            continue;
        };
        let ink = hsla(frame.ink).opacity((1. - age) as f32);
        for column in 0..count {
            if !grid.dark(column, row) || grid.in_finder(column, row) {
                continue;
            }
            for index in 0..DUST_PER_MODULE {
                let speck = speck(count, column, row, index, age);
                let middle = bounds.origin + point(cell * speck.x as f32, cell * speck.y as f32);
                paint_dot(middle, cell * (speck.size / 2.) as f32, ink, window);
            }
        }
    }
}

/// The ink disc over the middle with the white plane in it.
fn paint_logo(bounds: Bounds<Pixels>, frame: &CodeFrame, window: &mut Window, cx: &mut App) {
    let side = bounds.size.width * LOGO as f32;
    let radius = side / 2.;
    let middle = bounds.center();
    paint_dot(middle, radius, hsla(frame.ink), window);
    let disc = Bounds::centered_at(middle, size(side, side));
    window.with_rounded_content_mask(disc, Corners::all(radius), |window| {
        paint_streaks(middle, radius, &frame.plane, window);
        paint_plane(disc, &frame.plane, window, cx);
    });
}

fn paint_streaks(middle: Point<Pixels>, radius: Pixels, plane: &Plane, window: &mut Window) {
    if plane.streaks <= 0. {
        return;
    }
    let width = radius * STREAK_WIDTH as f32;
    let at = |(x, y): (f64, f64)| middle + point(radius * x as f32, radius * y as f32);
    for [from, till] in streaks(plane.travel) {
        let mut path = PathBuilder::stroke(width).with_style(PathStyle::Stroke(StrokeOptions {
            line_width: width.into(),
            line_cap: LineCap::Round,
            ..Default::default()
        }));
        path.move_to(at(from));
        path.line_to(at(till));
        if let Ok(path) = path.build() {
            window.paint_path(path, white().opacity((STREAK_ALPHA * plane.streaks) as f32));
        }
    }
}

fn paint_plane(disc: Bounds<Pixels>, plane: &Plane, window: &mut Window, cx: &mut App) {
    let factor = window.scale_factor();
    let device = |at: Point<Pixels>| at.map(|value| value.scale(factor));
    // The picture keeps one size and place; the matrix brings it to the
    // disc, so a growing card does not draw it anew each frame.
    let picture = Bounds::centered_at(disc.center(), size(px(PLANE_SIDE), px(PLANE_SIDE)));
    let within = |bounds: Bounds<Pixels>, (x, y): (f64, f64)| {
        bounds.origin + point(bounds.size.width * x as f32, bounds.size.height * y as f32)
    };
    let radius = disc.size.width / 2.;
    let shift = point(radius * plane.shift.0 as f32, radius * plane.shift.1 as f32);
    let anchor = within(picture, PLANE_ANCHOR);
    let center = within(picture, PLANE_CENTER);
    let scale = plane.scale as f32 * (disc.size.width / picture.size.width);
    let turn = |degrees: f64| radians(degrees.to_radians() as f32);
    let matrix = TransformationMatrix::unit()
        .translate(device(within(disc, PLANE_CENTER) + shift))
        .scale(size(scale, scale))
        .translate(device(anchor - center))
        .rotate(turn(plane.rotation - PLANE_AXIS_ANGLE))
        .scale(size(1., plane.width as f32))
        .rotate(turn(PLANE_AXIS_ANGLE))
        .translate(device(point(-anchor.x, -anchor.y)));
    let _ = window.paint_svg(
        picture,
        "peer-qr-plane".into(),
        Some(PLANE_SVG.as_bytes()),
        matrix,
        white().opacity(plane.opacity as f32),
        cx,
    );
}
