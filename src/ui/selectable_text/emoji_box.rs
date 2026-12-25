//! Where an inline emoji's picture goes in its slot of the text.
#![deny(clippy::indexing_slicing)]

use gpui_kit::*;
use std::ops::Range;

/// The size of an inline emoji's picture.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum EmojiFit {
    /// A custom emoji fills its slot, so that pictures put together from
    /// several of them have no gaps (tdesktop: 20px in a 20px slot).
    Slot,
    /// A plain emoji keeps a little air around it ([`EMOJI_SCALE`]).
    Text,
}

/// Edge of a plain inline emoji in ems (the slot is wider, `super::EMOJI_PAD`).
const EMOJI_SCALE: f32 = 1.4;
/// Width of an emoji's slot in ems, where the layout can't tell it.
const EMOJI_SLOT: f32 = 1.55;

/// The box for an emoji whose placeholder glyph occupies `rect` (one text
/// row), centred on the row.
pub(super) fn emoji_box(rect: Bounds<Pixels>, font: Pixels, fit: EmojiFit) -> Bounds<Pixels> {
    let advance = rect.size.width;
    let edge = match fit {
        EmojiFit::Slot => advance,
        EmojiFit::Text => font * EMOJI_SCALE,
    };
    let origin = point(
        rect.origin.x - (edge - advance) / 2.,
        rect.origin.y + (rect.size.height - edge) / 2.,
    );
    Bounds::new(origin, size(edge, edge))
}

/// The slot of the emoji whose placeholder is at `range`: one text row high.
pub(super) fn emoji_slot(
    layout: &TextLayout,
    range: &Range<usize>,
    font: Pixels,
) -> Option<Bounds<Pixels>> {
    let start = layout.position_for_index(range.start)?;
    let end = layout.position_for_index(range.end)?;
    let line_height = layout.line_height();
    // The slot's own advance when it sits on one line; at a wrap point
    // `position_for_index` reports the previous line's end for `start`, so
    // the slot is the box just before `end`.
    let (left, top, advance) = if (end.y - start.y).abs() < px(0.5) && end.x > start.x {
        (start.x, start.y, end.x - start.x)
    } else {
        (end.x - font * EMOJI_SLOT, end.y, font * EMOJI_SLOT)
    };
    Some(Bounds::new(point(left, top), size(advance, line_height)))
}

/// `slot` with its sides on whole device pixels: neighbouring slots share
/// the same edge, with no seam between their pictures.
pub(super) fn on_pixels(slot: Bounds<Pixels>, window: &Window) -> Bounds<Pixels> {
    let left = window.pixel_snap(slot.left());
    let top = window.pixel_snap(slot.top());
    let width = window.pixel_snap(slot.right()) - left;
    Bounds::new(point(left, top), size(width, slot.size.height))
}
