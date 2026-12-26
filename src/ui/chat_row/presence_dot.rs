//! The "online" dot on a row's avatar, in the accent colour.

use crate::ui::anim_layer::mirror;
use crate::ui::pressable::hover_fill;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// mokaGram's `dialogsOnlineBadge*`: a 10 ellipse under a 2 px pen of the
/// row's fill centred on its edge, so a dot of 8 in a box of 12.
const BOX: f32 = 12.;
const DOT: f32 = 8.;

/// The row or tile around an avatar with a dot: the dot's ring takes the
/// row's hover fill with it.
pub(in crate::ui) const PRESENCE_ROW: &str = "presence-row";

/// An avatar with the "online" dot at its bottom-right, ringed in the
/// sidebar color (contacts and the search's frequent people). The row
/// around it is the [`PRESENCE_ROW`] group.
pub(in crate::ui) fn with_presence_dot(
    avatar: impl IntoElement,
    online: bool,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let scale = if online { 1. } else { 0. };
    let over = theme.sidebar.blend(hover_fill(theme));
    with_presence_dot_scaled(avatar, scale, theme.primary, theme.sidebar, over)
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
    // The ring while the pointer is on the row.
    ring_over: Hsla,
) -> impl IntoElement {
    let dot = move |ring_over: Option<Hsla>| {
        div()
            .size(px(BOX * scale))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(ring)
            .when_some(ring_over, |this, over| {
                this.group_hover(PRESENCE_ROW, move |style| style.bg(over))
            })
            .child(div().size(px(DOT * scale)).rounded_full().bg(fill))
    };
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
                    // A video photo is drawn by the animation layer, over
                    // the row: the layer draws the dot again above it.
                    .child(mirror(dot(Some(ring_over)), move || {
                        dot(None).into_any_element()
                    })),
            )
        })
}
