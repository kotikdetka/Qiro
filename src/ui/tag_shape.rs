//! The shape of a Saved Messages tag: a rounded rectangle whose right side
//! runs to a point, with a dot at the point under a message. Ported from
//! Telegram Desktop (`PaintTagShape` in the message reactions, its
//! `TagShape` drawn with round joins).
#![deny(clippy::indexing_slicing)]

use super::chat_theme::accent;
use super::pressable::PressableDiv as _;
use gpui_kit::component::*;
use gpui_kit::*;

/// Height of a tag chip (`reactionInlineSize` and its padding).
pub(super) const TAG_HEIGHT: f32 = 22.;
/// Where a tag's text starts: padding 5, the 18 glyph, 3 between.
pub(super) const TAG_TEXT_LEFT: f32 = 26.;
/// The radius the round joins add around the inner outline.
const PEN: f32 = 3.;
/// Corner radius of the left side, joins included.
const CORNER: f32 = 6.;
/// How far the point stands out of the right side.
const POINT: f32 = 5.;
/// The dot's side, and its opacity.
const DOT: f32 = 5.;
const DOT_ALPHA: f32 = 0.6;

/// `steps` + 1 points of an arc; degrees grow clockwise on the screen.
fn arc(points: &mut Vec<(f32, f32)>, centre: (f32, f32), radius: f32, from: f32, to: f32) {
    let steps = 8;
    for step in 0..=steps {
        let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
        points.push((
            centre.0 + radius * angle.cos(),
            centre.1 + radius * angle.sin(),
        ));
    }
}

/// The outline of a tag `width` by `height`.
fn outline(width: f32, height: f32) -> Vec<(f32, f32)> {
    let (left, top, right, bottom) = (PEN, PEN, width - PEN, height - PEN);
    let middle = height / 2.;
    let slope = (-POINT).atan2(middle - top).to_degrees();
    let mut points = Vec::with_capacity(45);
    arc(&mut points, (left + PEN, top + PEN), CORNER, -180., -90.);
    arc(&mut points, (right - POINT, top), PEN, -90., slope);
    arc(&mut points, (right, middle), PEN, slope, -slope);
    arc(&mut points, (right - POINT, bottom), PEN, -slope, 90.);
    arc(&mut points, (left + PEN, bottom - PEN), CORNER, 90., 180.);
    points
}

/// The dot's circle at the point of a tag `width` by `height`.
fn dot(width: f32, height: f32) -> Vec<(f32, f32)> {
    let mut points = Vec::with_capacity(9);
    let centre = (width - PEN - 2. - DOT / 2., height / 2.);
    arc(&mut points, centre, DOT / 2., 0., 180.);
    arc(&mut points, centre, DOT / 2., 180., 360.);
    points
}

/// The fill behind a tag chip; the chip is `relative()` and has this as its
/// first child.
pub(super) fn tag_background(fill: Hsla, with_dot: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let place = |points: Vec<(f32, f32)>| -> Vec<Point<Pixels>> {
                points
                    .into_iter()
                    .map(|(x, y)| point(bounds.origin.x + px(x), bounds.origin.y + px(y)))
                    .collect()
            };
            let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let mut tag = PathBuilder::fill();
            tag.add_polygon(&place(outline(width, height)), true);
            if with_dot {
                // The dot is a hole (even-odd) filled again more lightly.
                let circle = place(dot(width, height));
                tag.add_polygon(&circle, true);
                let mut lighter = PathBuilder::fill();
                lighter.add_polygon(&circle, true);
                if let Ok(path) = lighter.build() {
                    window.paint_path(path, fill.opacity(DOT_ALPHA));
                }
            }
            if let Ok(path) = tag.build() {
                window.paint_path(path, fill);
            }
        },
    )
    .absolute()
    .inset_0()
}

/// A chip of the tags bar: the tag's shape without the dot
/// (`dialogsSearchTagBg`), its colours and content the caller's.
pub(super) fn tag_chip_frame(id: ElementId, fill: Hsla, cx: &App) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(px(TAG_HEIGHT))
        .pr(px(10.))
        .rounded(px(6.))
        .text_xs()
        .whitespace_nowrap()
        .cursor_pointer()
        .role(Role::Tab)
        .tab_index(0)
        .focus_ring_visible(cx.theme())
        .child(tag_background(fill, false))
}

/// The light accent fill of the "Unlock" chip.
pub(super) fn accent_tint() -> Hsla {
    Hsla::from(accent()).opacity(0.12)
}

#[cfg(test)]
mod tests {
    use super::{TAG_HEIGHT, dot, outline};

    #[test]
    fn a_tag_fills_its_box_and_points_right() {
        let points = outline(36., TAG_HEIGHT);
        for (x, y) in points.iter().chain(&dot(36., TAG_HEIGHT)) {
            assert!((-0.01..=36.01).contains(x) && (-0.01..=22.01).contains(y));
        }
        let tip = points.iter().copied().fold(
            (0., 0.),
            |best: (f32, f32), p| {
                if p.0 > best.0 { p } else { best }
            },
        );
        assert!((tip.0 - 36.).abs() < 0.05 && (tip.1 - 11.).abs() < 1.);
    }
}
