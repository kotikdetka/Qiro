//! The panel the `@`, `/` and `#` suggestions stand in, over the message
//! field (tdesktop `FieldAutocomplete`): rounded, at most 4.5 rows tall,
//! the lit row a pill in a tint of the accent, rows fading out at an edge
//! that hides more.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::folder_tabs_fit::fade_edges;
use crate::ui::menu_surface::RowHighlight as _;

/// `commandMenuWidthMax` less the panel's own margins.
const WIDTH_MAX: f32 = 560.;
/// `commandMenuRadius`.
const RADIUS: f32 = 18.;
/// `mentionHeight`.
const ROW: f32 = 40.;
/// `commandMenuRowSkip`: over and under a row's pill.
const ROW_SKIP: f32 = 2.;
/// Rows showing before the list scrolls (`FieldAutocomplete::recount`).
const ROWS_SHOWN: f32 = 4.5;
/// `mentionPhotoSize`.
pub(super) const PHOTO: f32 = 33.;

/// One row; the caller adds its role, its press and what it holds.
pub(in crate::ui) fn suggest_row(id: impl Into<ElementId>, lit: bool, cx: &App) -> Stateful<Div> {
    let tint = cx.theme().primary.opacity(0.14);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(ROW - 2. * ROW_SKIP))
        .my(px(ROW_SKIP))
        .px(px(8.))
        .rounded(px(ROW / 2. - ROW_SKIP))
        .text_size(px(13.))
        .cursor_pointer()
        .hover_highlight(tint, cx)
        .when(lit, |this| this.lit(tint, cx))
}

/// `sign` and what follows it, the `typed` characters in the accent.
pub(in crate::ui) fn typed_name(sign: char, name: &str, typed: usize, cx: &App) -> Div {
    let split = if typed == 0 {
        0
    } else {
        name.char_indices()
            .nth(typed)
            .map_or(name.len(), |(at, _)| at)
    };
    let (head, tail) = name.split_at_checked(split).unwrap_or(("", name));
    let (head, tail) = if typed == 0 {
        (String::new(), format!("{sign}{tail}"))
    } else {
        (format!("{sign}{head}"), tail.to_string())
    };
    div()
        .flex()
        .min_w_0()
        .child(div().flex_none().text_color(cx.theme().primary).child(head))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().muted_foreground)
                .child(tail),
        )
}

fn suggest_fill(cx: &App) -> Hsla {
    crate::ui::chat_theme::header_bars_bg(
        crate::ui::chat_theme::chat_header_bg().unwrap_or(cx.theme().popover.into()),
    )
    .into()
}

/// The panel round `rows`, scrolled by `scroll`.
pub(in crate::ui) fn suggest_panel(
    id: &'static str,
    label: &'static str,
    scroll: &ScrollHandle,
    rows: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    let fill = suggest_fill(cx);
    let hidden = (rows.len() as f32 - ROWS_SHOWN) * ROW;
    let edges = fade_edges(scroll.offset().y.as_f32(), hidden);
    // Glass has no colour of its own to fade into.
    let solid = crate::ui::glass::lens(GlassRole::Menu, cx).is_none();
    let fade = |angle: f32| {
        div()
            .absolute()
            .left_0()
            .right_0()
            .h(px(ROW / 2.))
            .bg(linear_gradient(
                angle,
                linear_color_stop(fill, 0.),
                linear_color_stop(fill.opacity(0.), 1.),
            ))
    };
    let list = div()
        .relative()
        .child(
            div()
                .id(id)
                .role(gpui_kit::Role::ListBox)
                .aria_label(label)
                .track_scroll(scroll)
                .flex()
                .flex_col()
                .max_h(px(ROW * ROWS_SHOWN))
                .overflow_y_scroll()
                .children(rows),
        )
        .when(solid && edges.start, |this| this.child(fade(180.).top_0()))
        .when(solid && edges.end, |this| this.child(fade(0.).bottom_0()));
    suggest_surface(id, list, cx)
}

/// What every suggestion over the field stands on, fading in.
pub(in crate::ui) fn suggest_surface(
    id: &'static str,
    content: impl IntoElement,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let fill = suggest_fill(cx);
    let panel = div()
        .debug_selector(move || id.into())
        // The history below would take the wheel first.
        .occlude()
        .w_full()
        .max_w(px(WIDTH_MAX))
        .px(px(6.))
        .py(px(8.))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(theme.foreground.opacity(0.10))
        .text_color(theme.popover_foreground)
        .glass_or(GlassRole::Menu, cx, |this| this.bg(fill))
        .child(content);
    if crate::ui::motion::interface_animations_off() {
        return panel.into_any_element();
    }
    // `emojiPanDuration`.
    panel
        .with_animation(
            (id, 0usize),
            Animation::new(std::time::Duration::from_millis(200)),
            |this, shown| this.opacity(shown),
        )
        .into_any_element()
}
