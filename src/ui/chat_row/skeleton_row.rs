//! The placeholder row a loading chat list shows.

use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::*;

/// kit Phase 9: a loading placeholder row for the chat list — a kit
/// `Skeleton` avatar circle plus two skeleton text lines, in the shape and
/// sizes of the two-line chat row it stands for.
pub(in crate::ui) fn chat_list_skeleton_row(
    index: usize,
    m: &qiro::density::DensityMetrics,
) -> impl IntoElement {
    div()
        .id(("chat-list-skeleton", index))
        .flex()
        .items_center()
        .gap(px(m.row_gap))
        .px(px(m.row_inset))
        .h(px(m.row_base))
        .flex_none()
        .child(
            Skeleton::new()
                .flex_none()
                .size(px(m.avatar))
                .rounded_full(),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .flex_1()
                .min_w_0()
                .child(
                    Skeleton::new()
                        .w(px(110.))
                        .max_w_full()
                        .h(px(12.))
                        .rounded_sm(),
                )
                .child(
                    Skeleton::new()
                        .w(px(190.))
                        .max_w_full()
                        .h(px(10.))
                        .rounded_sm()
                        .secondary(),
                ),
        )
}
