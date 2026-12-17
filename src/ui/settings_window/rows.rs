//! Row building blocks of settings pages: a titled group and a row that
//! opens something, with its current value on the right.
#![deny(clippy::indexing_slicing)]

use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariants};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

// Qiro's numbers (`docs/qiro-reference.md`, from its
// `settings_builder.cpp` and `settings.style`).
/// Card radius.
pub(in crate::ui) const CARD_RADIUS: f32 = 22.;
/// Rows sit this far in from the card's edge.
const CARD_PAD: f32 = 4.;
/// Between two cards (5 + 5 margins).
pub(in crate::ui) const CARD_GAP: f32 = 10.;
/// A settings row's height.
const ROW_HEIGHT: f32 = 40.;
/// A row's hover fill is a pill: half its height.
pub(in crate::ui) const ROW_RADIUS: f32 = ROW_HEIGHT / 2.;
/// Text of a row without an icon, from the row's edge.
const ROW_TEXT_X: f32 = 22.;
/// A row's icon from the row's edge; its title starts at 60.
const ROW_ICON_X: f32 = 20.;
const ROW_TITLE_X: f32 = 60.;

/// Qiro's chevron: a thin 10×14 stroke in the caption colour.
pub(in crate::ui) fn chevron(cx: &App) -> AnyElement {
    let color = cx.theme().muted_foreground;
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let at = |x: f32, y: f32| point(b.origin.x + px(x), b.origin.y + px(y));
            let mut path = PathBuilder::stroke(px(1.6));
            path.add_polygon(&[at(2., 2.), at(8., 7.), at(2., 12.)], false);
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .w(px(10.))
    .h(px(14.))
    .into_any_element()
}

/// A titled group of rows: Qiro's filled card (radius 22) under a
/// small grey heading set in from the card's edge.
/// Qiro's section heading over a card: small, bold, upper case, muted.
pub(in crate::ui) fn section_title_style() -> StyleRefinement {
    StyleRefinement::default().text_xs().font_semibold().pl_4()
}

/// Qiro's heading over a card: small, bold, upper case, muted.
pub(in crate::ui) fn section_heading(title: &str, cx: &App) -> Div {
    div()
        .text_xs()
        .font_semibold()
        .pl_4()
        .text_color(cx.theme().muted_foreground)
        .child(title.to_uppercase())
}

/// Qiro's filled card, empty: the caller sets its padding.
pub(in crate::ui) fn card(cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(CARD_RADIUS))
        .bg(cx.theme().tokens.group_box)
}

/// A muted note under a card, set in like its heading.
pub(in crate::ui) fn card_note(note: &str, cx: &App) -> Div {
    div()
        .text_xs()
        .px_4()
        .text_color(cx.theme().muted_foreground)
        .child(note.to_string())
}

/// A heading and a card holding sections that draw their own rows: they
/// share the card's fill, so they read as one card (Qiro).
pub(in crate::ui) fn titled_card(
    title: &'static str,
    sections: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_heading(title, cx))
        .child(card(cx).children(sections))
        .into_any_element()
}

pub(in crate::ui) fn group(
    title: Option<&'static str>,
    rows: impl IntoIterator<Item = AnyElement>,
) -> GroupBox {
    GroupBox::new()
        .fill()
        .content_style(
            StyleRefinement::default()
                .p(px(CARD_PAD))
                .gap_0()
                .rounded(px(CARD_RADIUS)),
        )
        .title_style(section_title_style())
        .when_some(title, |this, title| this.title(title.to_uppercase()))
        .children(rows)
}

/// A row that opens a screen or a page: title, then its current value in
/// the accent, or a chevron when it has none. A
/// kit button, for its hover fill, focus ring and keyboard press.
pub(in crate::ui) fn link_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    value: Option<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    link_row_icon(id, None, title, value, on_click, cx)
}

/// [`link_row`] led by an icon on a tinted tile (Qiro's settings rows).
pub(in crate::ui) fn link_row_icon(
    id: impl Into<ElementId>,
    icon: Option<IconName>,
    title: impl Into<SharedString>,
    value: Option<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    link_row_tinted(id, icon, None, title, value, on_click, cx)
}

/// A link row whose icon sits on a filled square of `tint` (white glyph),
/// as the settings list draws its pages; `None` is the soft accent tile.
pub(in crate::ui) fn link_row_tinted(
    id: impl Into<ElementId>,
    icon: Option<IconName>,
    tint: Option<Hsla>,
    title: impl Into<SharedString>,
    value: Option<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    tinted_row(id, icon, tint, title, value, false, on_click, cx)
}

/// A profile field (Qiro's "Information"): tinted icon, title, and the
/// value on the right in the accent colour, with no chevron.
pub(in crate::ui) fn info_row(
    id: impl Into<ElementId>,
    icon: IconName,
    tint: u32,
    title: impl Into<SharedString>,
    value: Option<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    tinted_row(
        id,
        Some(icon),
        Some(rgb(tint).into()),
        title,
        value,
        true,
        on_click,
        cx,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "the two row kinds share one body"
)]
fn tinted_row(
    id: impl Into<ElementId>,
    icon: Option<IconName>,
    tint: Option<Hsla>,
    title: impl Into<SharedString>,
    value: Option<SharedString>,
    info: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let title: SharedString = title.into();
    let accent = cx.theme().primary;
    // Qiro: a row that shows its value shows it in the accent, with no chevron.
    let info = info || value.is_some();
    let (tile, glyph) = match tint {
        Some(tint) => (tint, gpui_kit::white()),
        None => (accent.opacity(0.16), accent),
    };
    Button::new(id)
        .ghost()
        .rounded(px(ROW_RADIUS))
        .w_full()
        .h(px(ROW_HEIGHT))
        .pl(px(if icon.is_some() {
            ROW_ICON_X
        } else {
            ROW_TEXT_X
        }))
        .pr(px(18.))
        .accessibility_label(title.clone())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(ROW_TITLE_X - ROW_ICON_X - 24.))
                .w_full()
                .when_some(icon, |this, icon| {
                    this.child(
                        div()
                            .flex_none()
                            .size(px(24.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(tile)
                            .text_color(glyph)
                            .child(Icon::new(icon).size_4()),
                    )
                })
                .child(div().flex_1().min_w_0().text_sm().truncate().child(title))
                .when_some(value, |this, value| {
                    this.child(
                        div()
                            .flex_shrink(1.)
                            .min_w_0()
                            .max_w(relative(0.6))
                            .truncate()
                            .text_sm()
                            .text_color(if info {
                                accent
                            } else {
                                cx.theme().muted_foreground
                            })
                            .child(value),
                    )
                })
                .when(!info, |this| this.child(chevron(cx))),
        )
        .on_click(on_click)
        .into_any_element()
}

/// A link row with a second line under the title: what the row opens is
/// set to now (an auto-download network's caps, an export in progress).
pub(in crate::ui) fn detail_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    caption: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Button {
    let title: SharedString = title.into();
    Button::new(id)
        .ghost()
        .rounded(px(ROW_RADIUS))
        .w_full()
        .h_auto()
        .pl(px(ROW_TEXT_X))
        .pr(px(18.))
        .accessibility_label(title.clone())
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .py(px(6.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().truncate().child(title))
                        .child(
                            div()
                                .text_xs()
                                .truncate()
                                .text_color(cx.theme().muted_foreground)
                                .child(caption.into()),
                        ),
                )
                .child(chevron(cx)),
        )
        .on_click(on_click)
}

/// A row with a leading icon that acts or opens something: a chevron for a
/// screen inside Qiro, an external-link mark for a browser page, a copy
/// mark when it copies.
pub(in crate::ui) fn icon_row(
    id: impl Into<ElementId>,
    icon: IconName,
    title: &'static str,
    trailing: IconName,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    Button::new(id)
        .ghost()
        .rounded(px(ROW_RADIUS))
        .w_full()
        .h(px(ROW_HEIGHT))
        .pl(px(ROW_ICON_X))
        .pr(px(18.))
        .accessibility_label(title)
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .child(Icon::new(icon).size_4().text_color(muted))
                .child(div().flex_1().min_w_0().text_sm().truncate().child(title))
                .child(if trailing == IconName::ChevronRight {
                    chevron(cx)
                } else {
                    Icon::new(trailing)
                        .size_4()
                        .text_color(muted)
                        .into_any_element()
                }),
        )
        .on_click(on_click)
        .into_any_element()
}

/// A row that acts at once (Log out): icon and title in the danger color,
/// no chevron.
pub(in crate::ui) fn danger_row(
    id: impl Into<ElementId>,
    icon: IconName,
    title: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    Button::new(id)
        .ghost()
        .rounded(px(ROW_RADIUS))
        .w_full()
        .h(px(ROW_HEIGHT))
        .pl(px(ROW_ICON_X))
        .accessibility_label(title)
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .text_sm()
                .text_color(cx.theme().danger)
                .child(Icon::new(icon).size_4())
                .child(title),
        )
        .on_click(on_click)
        .into_any_element()
}

/// A row with a switch on the right, and an optional line under the title.
pub(in crate::ui) fn switch_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    caption: Option<&'static str>,
    checked: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let title: SharedString = title.into();
    div()
        .flex()
        .items_center()
        .gap_3()
        .w_full()
        .min_h(px(ROW_HEIGHT))
        .pl(px(ROW_TEXT_X))
        .pr(px(18.))
        .py_2()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().text_sm().child(title.clone()))
                .when_some(caption, |this, caption| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(caption),
                    )
                }),
        )
        .child(
            gpui_kit::component::switch::Switch::new(id)
                .checked(checked)
                .accessibility_label(title)
                .on_click(on_change),
        )
        .into_any_element()
}
