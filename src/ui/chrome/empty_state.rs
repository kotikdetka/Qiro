//! The empty state of a list page (no gifts, no subscriptions): a round
//! accent tile with the page's icon and one muted line, set in the upper
//! middle of the page instead of a lone line at its top.

use crate::ui::chat_theme::accent;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::*;

pub(in crate::ui) fn empty_state(
    id: &'static str,
    icon: IconName,
    line: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let tint: Hsla = accent().into();
    div()
        .id(id)
        .w_full()
        .pt(px(72.))
        .pb(px(24.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(14.))
        .child(
            div()
                .size(px(64.))
                .rounded_full()
                .bg(tint.opacity(0.14))
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(icon).with_size(px(30.)).text_color(tint)),
        )
        .child(
            div()
                .max_w(px(260.))
                .text_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(line.into()),
        )
}
