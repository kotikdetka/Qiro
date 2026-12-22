//! The "online" dot on a row's avatar, in the accent colour.

use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// mokaGram's `dialogsOnlineBadge*`: a 10 ellipse under a 2 px pen of the
/// row's fill centred on its edge, so a dot of 8 in a box of 12.
const BOX: f32 = 12.;
const DOT: f32 = 8.;

/// An avatar with the "online" dot at its bottom-right, ringed in the
/// sidebar color (contacts and the search's frequent people).
pub(in crate::ui) fn with_presence_dot(
    avatar: impl IntoElement,
    online: bool,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let scale = if online { 1. } else { 0. };
    with_presence_dot_scaled(avatar, scale, theme.primary, theme.sidebar)
}

/// [`with_presence_dot`] with the dot at `scale` (0 hidden, 1 full): the
/// 150 ms grow / shrink Telegram Desktop plays when a user goes online or
/// offline. The dot scales about its centre inside a fixed box, so the
/// avatar's layout never moves.
pub(in crate::ui) fn with_presence_dot_scaled(
    avatar: impl IntoElement,
    scale: f32,
    fill: Hsla,
    // The ring between dot and photo: the row's fill.
    ring: Hsla,
) -> impl IntoElement {
    div()
        .relative()
        .flex_none()
        .child(avatar)
        .when(scale > 0., |this| {
            this.child(
                div()
                    .absolute()
                    .right(px(-1.))
                    .bottom(px(1.))
                    .size(px(BOX))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(BOX * scale))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(ring)
                            .child(div().size(px(DOT * scale)).rounded_full().bg(fill)),
                    ),
            )
        })
}
