//! The unread count on a photo in mokaGram's narrow chat list, where the
//! row shows only the photo.

use super::compact_count;
use crate::ui::anim_layer::mirror;
use gpui_base::StyledExt;
use gpui_kit::*;

/// The 18 px pill on the photo's top right corner, in `bg`; a dot with no
/// number when `dot`.
pub(super) fn narrow_unread_badge(count: i32, dot: bool, bg: Hsla) -> Div {
    let label = (!dot).then(|| compact_count(count));
    let pill = move || {
        div()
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
            .children(label.clone())
    };
    // Over a video photo the animation layer draws the pill again.
    div()
        .absolute()
        .top_0()
        .right_0()
        .child(mirror(pill(), move || pill().into_any_element()))
}
