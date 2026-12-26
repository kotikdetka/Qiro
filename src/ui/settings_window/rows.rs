//! Row building blocks of settings pages: a titled group and a row that
//! opens something, with its current value on the right.
#![deny(clippy::indexing_slicing)]

use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariants};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch_row::SwitchRowExt as _;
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
pub(in crate::ui) const ROW_HEIGHT: f32 = 40.;
/// A row's hover fill is a pill: half its height.
pub(in crate::ui) const ROW_RADIUS: f32 = ROW_HEIGHT / 2.;
/// A row's title and value (Telegram Desktop `boxTextStyle`).
pub(in crate::ui) const ROW_TITLE_SIZE: Rems = Rems(14. / 16.);
/// The line under a title and the note under a card.
pub(in crate::ui) const ROW_CAPTION_SIZE: Rems = Rems(13. / 16.);
/// Text of a row without an icon, from the row's edge.
pub(in crate::ui) const ROW_TEXT_X: f32 = 22.;
/// A row's icon from the row's edge; its title starts at 60.
pub(in crate::ui) const ROW_ICON_X: f32 = 20.;
pub(in crate::ui) const ROW_TITLE_X: f32 = 60.;
/// mokaGram `CustomizeBox`: the icon's 30 px plate, 16 in from the card
/// (the card's own 4 px pad counted).
const ICON_PLATE: f32 = 30.;
const ICON_PLATE_X: f32 = 16. - CARD_PAD;

thread_local! {
    /// The lowered query of the section window's search while its page is
    /// drawn (`RowFilter`); rows that do not match it draw nothing.
    static ROW_FILTER: std::cell::Cell<Option<std::rc::Rc<str>>> =
        const { std::cell::Cell::new(None) };
}

/// Filters the rows drawn while it lives by `query` (mokaGram's search in
/// a section window: a row stays when its title or note holds the query).
/// shortcut: rows are dropped one by one and a card whose rows all go
/// shows no frame, upgrade to a filtered model if sections get long.
pub(in crate::ui) struct RowFilter(());

impl RowFilter {
    /// `None` when the query is blank: nothing is filtered.
    pub(in crate::ui) fn new(query: &str) -> Option<Self> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return None;
        }
        ROW_FILTER.with(|f| f.set(Some(query.into())));
        Some(Self(()))
    }
}

impl Drop for RowFilter {
    fn drop(&mut self) {
        ROW_FILTER.with(|f| f.set(None));
    }
}

/// Whether a section search is filtering the rows being drawn.
pub(in crate::ui) fn filtering() -> bool {
    ROW_FILTER.with(|f| {
        let query = f.take();
        let on = query.is_some();
        f.set(query);
        on
    })
}

/// Whether a row titled `title` (with `note`) is filtered out.
fn filtered_out(title: &str, note: Option<&str>) -> bool {
    ROW_FILTER.with(|f| {
        let query = f.take();
        let out = query.as_deref().is_some_and(|q| {
            !title.to_lowercase().contains(q) && !note.is_some_and(|n| n.to_lowercase().contains(q))
        });
        f.set(query);
        out
    })
}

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
    StyleRefinement::default()
        .text_size(ROW_CAPTION_SIZE)
        .font_semibold()
        .pl_4()
}

/// Qiro's heading over a card: small, bold, upper case, muted.
pub(in crate::ui) fn section_heading(title: &str, cx: &App) -> Div {
    if filtering() {
        return div();
    }
    div()
        .text_size(ROW_CAPTION_SIZE)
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
    if filtering() {
        return div();
    }
    div()
        .text_size(ROW_CAPTION_SIZE)
        .px_4()
        .text_color(cx.theme().muted_foreground)
        .child(crate::ui::earn::star_text(note.to_string()))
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
    let searching = filtering();
    let title = title.filter(|_| !searching);
    GroupBox::new()
        .fill()
        .content_style(
            StyleRefinement::default()
                // Searching: a card whose rows all went leaves no frame.
                .p(px(if searching { 0. } else { CARD_PAD }))
                .gap_0()
                .rounded(px(CARD_RADIUS)),
        )
        .title_style(section_title_style())
        .when_some(title, |this, title| this.title(title.to_uppercase()))
        .children(rows)
}

/// [`group`] whose heading carries mokaGram's «Сбросить» on the right
/// while `reset` is given: something in the group is off its default.
pub(in crate::ui) fn group_with_reset(
    id: &'static str,
    title: &'static str,
    rows: impl IntoIterator<Item = AnyElement>,
    reset: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
    cx: &App,
) -> GroupBox {
    let Some(reset) = reset.filter(|_| !filtering()) else {
        return group(Some(title), rows);
    };
    let heading = div()
        .flex()
        .items_end()
        .w_full()
        .pr_4()
        .child(div().flex_1().min_w_0().child(title.to_uppercase()))
        .child(
            div()
                .id(id)
                .cursor_pointer()
                .text_size(ROW_TITLE_SIZE)
                .font_normal()
                .text_color(cx.theme().primary)
                .child(qiro::lang::tr(qiro::lang::keys::Q_EXTRAS_RESET_GROUP))
                .on_click(reset),
        );
    group(None, rows).title(heading)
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
    if filtered_out(&title, None) {
        return div().into_any_element();
    }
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
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(ROW_TITLE_SIZE)
                        .truncate()
                        .child(title),
                )
                .when_some(value, |this, value| {
                    this.child(
                        div()
                            .flex_shrink(1.)
                            .min_w_0()
                            .max_w(relative(0.6))
                            .truncate()
                            .text_size(ROW_TITLE_SIZE)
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
                        .child(div().text_size(ROW_TITLE_SIZE).truncate().child(title))
                        .child(
                            div()
                                .text_size(ROW_CAPTION_SIZE)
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
                .gap(px(ROW_TITLE_X - ROW_ICON_X - 24.))
                .w_full()
                .child(crate::ui::pressable::row_icon(icon).text_color(muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(ROW_TITLE_SIZE)
                        .truncate()
                        .child(title),
                )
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
    act_row(id, icon, title, cx.theme().danger, on_click)
}

/// [`danger_row`] for an action that takes nothing away (Lock now).
pub(in crate::ui) fn action_row(
    id: impl Into<ElementId>,
    icon: IconName,
    title: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    act_row(id, icon, title, cx.theme().foreground, on_click)
}

fn act_row(
    id: impl Into<ElementId>,
    icon: IconName,
    title: &'static str,
    ink: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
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
                .gap(px(ROW_TITLE_X - ROW_ICON_X - 24.))
                .w_full()
                .text_size(ROW_TITLE_SIZE)
                .text_color(ink)
                .child(crate::ui::pressable::row_icon(icon))
                .child(title),
        )
        .on_click(on_click)
        .into_any_element()
}

/// A choice among several values: the title, then the current one in the
/// accent with a down chevron; a click opens the list with a tick.
pub(in crate::ui) fn choice_row<T: Copy + PartialEq + 'static>(
    id: &'static str,
    title: &'static str,
    options: Vec<(T, SharedString)>,
    current: T,
    disabled: bool,
    on_pick: impl Fn(T, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    if filtered_out(title, None) {
        return div().into_any_element();
    }
    let shown = options
        .iter()
        .find(|(value, _)| *value == current)
        .map(|(_, label)| label.clone())
        .unwrap_or_default();
    let on_pick = std::rc::Rc::new(on_pick);
    div()
        .flex()
        .items_center()
        .gap_3()
        .w_full()
        .min_h(px(ROW_HEIGHT))
        .pl(px(ROW_TEXT_X))
        .pr(px(8.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .py(px(6.))
                .text_size(ROW_TITLE_SIZE)
                .child(title),
        )
        .child(
            Button::new(id)
                .small()
                .ghost()
                .flex_none()
                .rounded_full()
                .label(shown.clone())
                .accessibility_label(format!("{title}: {shown}"))
                .text_color(cx.theme().primary)
                .dropdown_caret(true)
                .disabled(disabled)
                .dropdown_menu(move |mut menu, _, _| {
                    for (value, label) in options.clone() {
                        let on_pick = on_pick.clone();
                        menu = menu.item(
                            PopupMenuItem::new(label)
                                .checked(value == current)
                                .on_click(move |_, window, cx| on_pick(value, window, cx)),
                        );
                    }
                    menu
                }),
        )
        .into_any_element()
}

/// A field of a form box under its muted name.
pub(in crate::ui) fn field_block(label: &'static str, field: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(ROW_CAPTION_SIZE)
                .pl_4()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(field)
}

/// What a form refused, in the danger colour above its button.
pub(in crate::ui) fn refusal_line(line: impl Into<SharedString>) -> Div {
    div()
        .text_size(ROW_CAPTION_SIZE)
        .px_4()
        .text_color(crate::ui::chat_theme::danger())
        .child(line.into())
}

/// A box's side action (Forgot password, Resend code): accent text, no fill.
pub(in crate::ui) fn side_action(
    id: impl Into<ElementId>,
    label: &'static str,
    cx: &App,
) -> Button {
    Button::new(id)
        .label(label)
        .ghost()
        .rounded_full()
        .h(px(36.))
        .px_4()
        .text_size(ROW_TITLE_SIZE)
        .text_color(cx.theme().primary)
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
    switch_row_with_default(id, title, caption, checked, None, on_change, cx)
}

/// [`switch_row`] that knows its default: while the value differs, a
/// round ↺ before the switch puts it back (mokaGram's section windows,
/// `menuIconRestore` in a 32 px button).
pub(in crate::ui) fn switch_row_with_default(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    caption: Option<&'static str>,
    checked: bool,
    default: Option<bool>,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    switch_row_icon(id, None, title, caption, checked, default, on_change, cx)
}

/// [`switch_row_with_default`] with mokaGram's leading icon
/// (`CustomizeBox` rows: the glyph centred in a 30 px plate 16 in from
/// the card, the text from 58).
#[allow(clippy::too_many_arguments)]
pub(in crate::ui) fn switch_row_icon(
    id: impl Into<ElementId>,
    icon: Option<IconName>,
    title: impl Into<SharedString>,
    caption: Option<&'static str>,
    checked: bool,
    default: Option<bool>,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let title: SharedString = title.into();
    if filtered_out(&title, caption) {
        return div().into_any_element();
    }
    let id: ElementId = id.into();
    let on_change = std::rc::Rc::new(on_change);
    let reset = default.filter(|&d| d != checked).map(|d| {
        let on_change = on_change.clone();
        Button::new(ElementId::NamedChild(
            std::sync::Arc::new(id.clone()),
            "reset".into(),
        ))
        .icon(IconName::RotateCcw)
        .custom(crate::ui::composer_ui::still_icon_button(cx))
        .rounded_full()
        .size(px(32.))
        .accessibility_label(qiro::lang::tr(qiro::lang::keys::Q_EXTRAS_RESET_DEFAULT))
        .on_click(move |_, window, cx| on_change(&d, window, cx))
    });
    div()
        .flex()
        .items_center()
        .gap_3()
        .w_full()
        .min_h(px(ROW_HEIGHT))
        .pl(px(if icon.is_some() {
            ICON_PLATE_X
        } else {
            ROW_TEXT_X
        }))
        .pr(px(18.))
        .py_2()
        .when_some(icon, |this, icon| {
            this.child(
                div()
                    .flex_none()
                    .w(px(ICON_PLATE))
                    .flex()
                    .justify_center()
                    .child(crate::ui::pressable::row_icon(icon)),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(ROW_TITLE_SIZE)
                        .child(crate::ui::earn::star_text(title.clone())),
                )
                .when_some(caption, |this, caption| {
                    this.child(
                        div()
                            .text_size(ROW_CAPTION_SIZE)
                            .text_color(cx.theme().muted_foreground)
                            .child(caption),
                    )
                }),
        )
        .children(reset)
        .child(
            gpui_kit::component::switch::Switch::new(id)
                .checked(checked)
                .accessibility_label(title)
                .on_click(move |on, window, cx| on_change(on, window, cx)),
        )
        .switch_row()
        .into_any_element()
}

/// A row with a value stepped by − and + (Ghost's schedule hours).
/// `on_step` gets −1 or +1.
pub(in crate::ui) fn stepper_row(
    id: &'static str,
    title: impl Into<SharedString>,
    value: impl Into<SharedString>,
    on_step: impl Fn(&i32, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let title: SharedString = title.into();
    if filtered_out(&title, None) {
        return div().into_any_element();
    }
    let on_step = std::rc::Rc::new(on_step);
    let step = |delta: i32| {
        let on_step = on_step.clone();
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| on_step(&delta, window, cx)
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_h(px(ROW_HEIGHT))
        .pl(px(ROW_TEXT_X))
        .pr(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(ROW_TITLE_SIZE)
                .child(title),
        )
        .child(
            Button::new((id, 0usize))
                .ghost()
                .small()
                .icon(IconName::Minus)
                .accessibility_label(qiro::lang::tr(qiro::lang::keys::Q_EXTRAS_STEP_LESS))
                .on_click(step(-1)),
        )
        .child(
            div()
                .min_w(px(48.))
                .text_center()
                .text_size(ROW_TITLE_SIZE)
                .text_color(cx.theme().primary)
                .child(value.into()),
        )
        .child(
            Button::new((id, 1usize))
                .ghost()
                .small()
                .icon(IconName::Plus)
                .accessibility_label(qiro::lang::tr(qiro::lang::keys::Q_EXTRAS_STEP_MORE))
                .on_click(step(1)),
        )
        .into_any_element()
}
