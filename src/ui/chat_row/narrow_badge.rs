//! The unread count on a photo in mokaGram's narrow chat list, where the
//! row shows only the photo.

use super::compact_count;
use gpui_base::StyledExt;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// The 18 px pill on the photo's top right corner, in `bg`; a dot with no
/// number when `dot`.
pub(super) fn narrow_unread_badge(count: i32, dot: bool, bg: Hsla) -> Div {
    div()
        .absolute()
        .top_0()
        .right_0()
        .min_w(px(18.))
        .h(px(18.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(bg)
        .text_color(white())
        .text_size(px(11.))
        .font_semibold()
        .when(!dot, |this| this.child(compact_count(count)))
}
