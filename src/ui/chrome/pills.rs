//! The pills at the foot of a box (mokaGram `BoxParts::Pill`): 40 tall,
//! 15 a side, fully round.

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::StyledExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::*;

const HEIGHT: f32 = 40.;

fn pill(button: Button) -> Button {
    button
        .rounded_full()
        .flex_none()
        .h(px(HEIGHT))
        .px(px(15.))
        .text_size(px(14.))
        .font_semibold()
}

/// `PillActive`: the box's own action, on the accent.
pub(in crate::ui) fn active_pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Button {
    pill(Button::new(id).label(label).primary())
}

/// `PillLight`: accent text on the card colour.
pub(in crate::ui) fn light_pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let surface: Hsla = cx.theme().tokens.group_box.into();
    pill(Button::new(id).label(label).ghost())
        .bg(surface)
        .text_color(cx.theme().primary)
}

/// The row they stand in, against the right edge.
pub(in crate::ui) fn pill_row() -> Div {
    div().flex().items_center().justify_end().gap_2().w_full()
}
