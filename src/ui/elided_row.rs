//! One line made of text stretches and pictures (emoji), ending in an
//! ellipsis at the piece that does not fit. A flex row cannot do this: it
//! cuts a stretch in the middle of the line with no ellipsis.
#![deny(clippy::indexing_slicing)]

use gpui_kit::*;

/// A piece of the line, in typing order.
pub(super) enum Piece {
    Text(Div),
    Picture(AnyElement),
}

/// The line, as wide as its box allows. The pieces take the text style
/// around them.
pub(super) fn elided_row(pieces: Vec<Piece>) -> Div {
    let pieces = pieces
        .into_iter()
        .map(|piece| match piece {
            Piece::Text(text) => Slot::new(text.truncate().into_any_element(), true),
            Piece::Picture(picture) => Slot::new(picture, false),
        })
        .collect();
    div()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .child(ElidedRow {
            pieces,
            dots: Slot::new(div().child("\u{2026}").into_any_element(), true),
        })
}

struct Slot {
    element: AnyElement,
    is_text: bool,
    size: Size<Pixels>,
    shown: bool,
}

impl Slot {
    fn new(element: AnyElement, is_text: bool) -> Self {
        Self {
            element,
            is_text,
            size: Size::default(),
            shown: false,
        }
    }

    fn measure(&mut self, window: &mut Window, cx: &mut App) {
        let whole = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        self.size = self.element.layout_as_root(whole, window, cx);
    }

    fn place(&mut self, x: Pixels, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let y = (bounds.size.height - self.size.height) / 2.;
        self.element
            .prepaint_at(bounds.origin + point(x, y), window, cx);
        self.shown = true;
    }
}

struct ElidedRow {
    pieces: Vec<Slot>,
    dots: Slot,
}

/// The piece the line ends in and where that piece starts, when `widths`
/// do not fit in `room`. Every piece before it leaves room for the ellipsis.
fn cut(widths: &[Pixels], dots: Pixels, room: Pixels) -> Option<(usize, Pixels)> {
    let total = widths.iter().fold(px(0.), |sum, width| sum + *width);
    // Box edges are rounded to whole pixels.
    if total <= room + px(1.) {
        return None;
    }
    let mut x = px(0.);
    for (index, width) in widths.iter().enumerate() {
        if x + *width + dots > room {
            return Some((index, x));
        }
        x += *width;
    }
    None
}

impl Element for ElidedRow {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.dots.measure(window, cx);
        let mut whole = size(px(0.), self.dots.size.height);
        for piece in &mut self.pieces {
            piece.measure(window, cx);
            whole.width += piece.size.width;
            whole.height = whole.height.max(piece.size.height);
        }
        let mut style = Style::default();
        style.size.width = whole.width.ceil().into();
        style.size.height = whole.height.into();
        style.min_size.width = px(0.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let widths: Vec<Pixels> = self.pieces.iter().map(|piece| piece.size.width).collect();
        let end = cut(&widths, self.dots.size.width, bounds.size.width);
        let mut x = px(0.);
        for (index, piece) in self.pieces.iter_mut().enumerate() {
            match end {
                Some((last, _)) if index == last => {
                    if piece.is_text {
                        // Narrower than the stretch even when only what
                        // follows it does not fit, so the ellipsis shows.
                        let room = (bounds.size.width - x).min(piece.size.width - px(1.));
                        let room = size(
                            AvailableSpace::Definite(room.max(px(0.))),
                            AvailableSpace::MaxContent,
                        );
                        piece.element.layout_as_root(room, window, cx);
                        piece.place(x, bounds, window, cx);
                    } else {
                        self.dots.place(x, bounds, window, cx);
                    }
                    return;
                }
                _ => {
                    piece.place(x, bounds, window, cx);
                    x += piece.size.width;
                }
            }
        }
    }

    fn paint(
        &mut self,
        _global_id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for slot in self.pieces.iter_mut().chain([&mut self.dots]) {
            if slot.shown {
                slot.element.paint(window, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::cut;
    use gpui_kit::px;

    #[test]
    fn the_line_ends_at_the_first_piece_that_leaves_no_room_for_the_ellipsis() {
        let widths = [px(100.), px(18.), px(60.)];
        assert_eq!(cut(&widths, px(10.), px(178.)), None);
        // The last stretch is cut.
        assert_eq!(cut(&widths, px(10.), px(150.)), Some((2, px(118.))));
        // The picture gives way to the ellipsis.
        assert_eq!(cut(&widths, px(10.), px(120.)), Some((1, px(100.))));
        // The first stretch is cut, not clipped.
        assert_eq!(cut(&widths, px(10.), px(80.)), Some((0, px(0.))));
    }
}
