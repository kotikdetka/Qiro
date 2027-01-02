//! The parts of the edit box of a bot, a group or a channel (Telegram
//! Desktop `boxes/peers/edit_peer_info_box.cpp`): the photo beside the
//! name, the description, then cards of rows parted by full-width strips
//! that hold the notes.
#![deny(clippy::indexing_slicing)]

use super::pressable::{PressableDiv as _, hover_fill};
use super::settings_window::rows::{card, section_heading};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use qiro::lang::{keys, tr};

/// tdesktop `boxWideWidth`.
const BOX_WIDTH: f32 = 364.;
const PAD: f32 = 10.;
const ROW_HEIGHT: f32 = 38.;
/// The text left at which a field starts to show how much fits.
const COUNTER_FROM: i64 = 20;

/// One piece of the list under the fields.
pub(super) enum EditItem {
    /// A row; the rows that follow one another share a card.
    Row(AnyElement),
    /// Text on the strip under the card.
    Note(AnyElement),
    /// An empty strip: the next row starts a new card.
    Gap,
}

impl EditItem {
    pub(super) fn row(row: impl IntoElement) -> Self {
        Self::Row(row.into_any_element())
    }
}

/// The window of an edit box: its width, its title at the left, no ✕.
pub(super) fn edit_box(dialog: Dialog, title: &'static str) -> Dialog {
    dialog
        .overlay(true)
        .close_button(false)
        .w(px(BOX_WIDTH))
        .px_0()
        .pb(px(PAD))
        .title(
            super::shell::dialog_heading(title)
                .w_full()
                .pl(px(24.))
                .text_left(),
        )
}

/// The footer's buttons, in from the window's edge.
pub(super) fn edit_footer() -> Div {
    div().flex().justify_end().gap(px(6.)).px(px(PAD))
}

/// A footer button: a small quiet pill with accent text at the right
/// (tdesktop `defaultBoxButton`), not the footer's wide one.
pub(super) fn edit_button(id: &'static str, label: &'static str, cx: &App) -> Button {
    let ink = cx.theme().foreground;
    Button::new(id)
        .label(label)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(ink.opacity(0.04))
                .foreground(cx.theme().primary)
                .hover(ink.opacity(0.08))
                .active(ink.opacity(0.12)),
        )
        .flex_none()
        .h(px(34.))
        .px(px(15.))
}

/// The photo, and the name in its field with the label inside it.
pub(super) fn identity_row(
    photo: AnyElement,
    label: &'static str,
    name: &Entity<InputState>,
    emoji: AnyElement,
    left: i64,
    window: &Window,
    cx: &App,
) -> Div {
    let accent = cx.theme().primary;
    let focused = name.read(cx).focus_handle(cx).is_focused(window);
    let field = name.clone();
    div()
        .flex()
        .items_center()
        .gap(px(27.))
        .pt(px(15.))
        .pl(px(22.))
        .pr(px(22.))
        .child(div().flex_none().child(photo))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(px(55.))
                .flex()
                .items_center()
                .gap_1()
                .pl(px(12.))
                .pr(px(6.))
                .rounded(px(12.))
                .border_2()
                .border_color(if focused { accent } else { accent.opacity(0.) })
                .bg(cx.theme().tokens.group_box)
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    field.update(cx, |field, cx| field.focus(window, cx));
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .text_color(accent)
                                .truncate()
                                .child(label),
                        )
                        .child(
                            Input::new(name)
                                .appearance(false)
                                .aria_label(label)
                                .h(px(24.))
                                .px_0(),
                        ),
                )
                .children(counter(left, cx))
                .child(emoji),
        )
}

/// "Description (optional)" over its field.
pub(super) fn description_card(about: &Entity<TextareaState>, left: i64, cx: &App) -> Div {
    let label = tr(keys::CREATE_GROUP_DESCRIPTION);
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().px(px(PAD)).child(section_heading(label, cx)))
        .child(
            div()
                .mx(px(22.))
                .rounded(px(18.))
                .bg(cx.theme().tokens.group_box)
                // The field pads its own text.
                .child(Textarea::new(about).appearance(false).aria_label(label))
                .children(counter(left, cx).map(|counter| {
                    div()
                        .flex()
                        .justify_end()
                        .px(px(15.))
                        .pb(px(8.))
                        .child(counter)
                })),
        )
}

/// How many characters are left, once few are.
fn counter(left: i64, cx: &App) -> Option<Div> {
    (left <= COUNTER_FROM).then(|| {
        div()
            .flex_none()
            .text_size(px(13.))
            .text_color(if left < 0 {
                cx.theme().danger
            } else {
                cx.theme().muted_foreground
            })
            .child(left.to_string())
    })
}

/// Why a field or the photo was refused.
pub(super) fn edit_error(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .px(px(26.))
        .text_size(px(13.))
        .text_color(cx.theme().danger)
        .child(text.into())
        .into_any_element()
}

/// A row: its icon on a coloured tile, then the label. The caller adds a
/// value and the click.
pub(super) fn edit_row(
    id: &'static str,
    icon: IconName,
    label: impl Into<SharedString>,
    destructive: bool,
    cx: &App,
) -> Stateful<Div> {
    let label = label.into();
    let theme = cx.theme();
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .flex()
        .items_center()
        .gap(px(16.))
        .mx(px(4.))
        .h(px(ROW_HEIGHT))
        .pl(px(20.))
        .pr(px(22.))
        .rounded(px(ROW_HEIGHT / 2.))
        .cursor_pointer()
        .text_sm()
        .when(destructive, |row| row.text_color(theme.danger))
        .role(Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        .hover(|s| s.bg(hover_fill(cx.theme())))
        .active(|s| s.bg(cx.theme().foreground.opacity(0.10)))
        .focus_ring_visible(theme)
        .child(
            div()
                .flex_none()
                .size(px(24.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(tint(&icon)))
                .text_color(gpui_kit::white())
                .child(Icon::new(icon).size_4()),
        )
        .child(div().flex_1().min_w_0().truncate().child(label))
}

/// The value at the end of a row, in the accent.
pub(super) fn edit_value(value: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex_shrink(1.)
        .min_w_0()
        .max_w(relative(0.5))
        .truncate()
        .text_sm()
        .text_color(cx.theme().primary)
        .child(value.into())
}

/// A row with a switch. The switch has no handler of its own, so the click
/// reaches the row; `locked` puts a lock before it.
pub(super) fn edit_toggle(
    id: &'static str,
    icon: IconName,
    label: impl Into<SharedString>,
    on: bool,
    locked: bool,
    cx: &App,
) -> Stateful<Div> {
    let label = label.into();
    let muted = cx.theme().muted_foreground;
    edit_row(id, icon, label.clone(), false, cx)
        .aria_selected(on)
        .when(locked, |row| {
            row.child(Icon::new(IconName::Lock).size(px(16.)).text_color(muted))
        })
        .child(
            Switch::new((id, 1u64))
                .checked(on)
                .accessibility_label(label),
        )
}

/// The tile's colour (tdesktop `st::menuIcon…` backgrounds of the box).
fn tint(icon: &IconName) -> u32 {
    match icon {
        IconName::Link | IconName::Globe | IconName::UserPlus => 0x34c759,
        IconName::Share2 | IconName::Megaphone => 0x34aadc,
        IconName::SlidersHorizontal | IconName::Shield | IconName::MessageCircle => 0xff9500,
        IconName::Pencil | IconName::Settings | IconName::ListClock | IconName::EyeOff => 0x8e8e93,
        IconName::Palette | IconName::Languages | IconName::Gem => 0xaf52de,
        IconName::Heart | IconName::Hand => 0xff2d55,
        IconName::Trash | IconName::UserX | IconName::CircleMinus => 0xf2544c,
        IconName::MessagesSquare | IconName::PenLine => 0x2ec4b6,
        IconName::ShieldCheck | IconName::CircleUser => 0x5856d6,
        IconName::Star | IconName::Crown => 0xf5a623,
        _ => 0x3a8bff,
    }
}

/// The rows in cards, with the strips between them. The first card stands
/// under an empty strip, which parts it from the fields.
pub(super) fn edit_cards(items: Vec<EditItem>, cx: &App) -> AnyElement {
    let strip = || div().w_full().flex_none().bg(cx.theme().secondary);
    let mut column = div().flex().flex_col().w_full();
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut gap = true;
    let wrap = |rows: Vec<AnyElement>| div().p(px(PAD)).child(card(cx).py(px(4.)).children(rows));
    for item in items {
        match item {
            EditItem::Row(row) => {
                if gap {
                    column = column.child(strip().h(px(8.)));
                    gap = false;
                }
                rows.push(row);
            }
            EditItem::Note(note) => {
                if !rows.is_empty() {
                    column = column.child(wrap(std::mem::take(&mut rows)));
                }
                column = column.child(
                    strip()
                        .px(px(22.))
                        .py(px(11.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(cx.theme().muted_foreground)
                        .child(note),
                );
                gap = false;
            }
            EditItem::Gap => {
                if !rows.is_empty() {
                    column = column.child(wrap(std::mem::take(&mut rows)));
                    gap = true;
                }
            }
        }
    }
    if !rows.is_empty() {
        column = column.child(wrap(rows));
    }
    column.into_any_element()
}
