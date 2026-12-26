//! Buttons inside a rich message: pill rows and the chips of a paragraph
//! (`iv_markdown_button_row`).

use super::*;
use crate::ui::message_payments::{
    button_icon, button_is_pressable, button_label, callback_key, corner_icon, corner_mark,
};
use gpui_kit::component::button::ButtonCustomVariant;
use qiro::rich::RichAlign;
use qiro::telegram::envelope::{InlineKeyboardButton, InlineKeyboardButtonStyle};

/// `iv.style` rich button rows.
const HEIGHT: f32 = 26.;
const PADDING: f32 = 17.;
const GAP: f32 = 6.;
const TEXT: f32 = 13.;

/// A row of buttons: equal widths across the message, or their own widths
/// at the side `align` names.
pub(super) fn rich_buttons(
    (index, part): (usize, usize),
    buttons: &[InlineKeyboardButton],
    align: Option<RichAlign>,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let row = div()
        .id(look.id("buttons", (index << 20) | part))
        .w_full()
        .min_w_0()
        .flex()
        .gap(px(GAP))
        .map(|this| match align {
            None => this,
            Some(RichAlign::Left) => this.flex_wrap(),
            Some(RichAlign::Center) => this.flex_wrap().justify_center(),
            Some(RichAlign::Right) => this.flex_wrap().justify_end(),
        });
    let cells: Vec<AnyElement> = buttons
        .iter()
        .enumerate()
        .map(|(number, button)| {
            let element = rich_button(number, button, look, cx);
            let corner = corner_icon(&button.kind).map(|icon| {
                corner_mark(icon, colours(button.style).1)
                    .top(px(5.))
                    .right(px(6.))
            });
            div()
                .relative()
                .min_w_0()
                .when(align.is_none(), |this| this.flex_1())
                .child(element.w_full())
                .children(corner)
                .into_any_element()
        })
        .collect();
    row.children(cells).into_any_element()
}

/// The plate and the text of a button of `style` on the message being drawn.
fn colours(style: InlineKeyboardButtonStyle) -> (Hsla, Hsla) {
    let outgoing = crate::ui::chat_palette::painting_outgoing();
    let ink = quote_ink();
    let tinted = |colour: Hsla| (colour.opacity(0.12), colour);
    match style {
        InlineKeyboardButtonStyle::Default if outgoing => tinted(ink),
        InlineKeyboardButtonStyle::Default => (fill_muted().into(), text_primary().into()),
        InlineKeyboardButtonStyle::Primary if outgoing => (ink, accent().into()),
        InlineKeyboardButtonStyle::Primary => (accent().into(), text_on_fill().into()),
        // Green and red do not read on the accent bubble: its own ink does.
        InlineKeyboardButtonStyle::Success | InlineKeyboardButtonStyle::Danger if outgoing => {
            tinted(ink)
        }
        InlineKeyboardButtonStyle::Success => tinted(success().into()),
        InlineKeyboardButtonStyle::Danger => tinted(danger().into()),
        InlineKeyboardButtonStyle::Link => (gpui_kit::transparent_black(), ink),
    }
}

fn rich_button(
    number: usize,
    button: &InlineKeyboardButton,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> Button {
    let (chat_id, message_id) = (look.chat_id, look.message_id);
    let label = button_label(button);
    let (fill, ink) = colours(button.style);
    let waiting = callback_key(&button.kind).is_some_and(|key| {
        look.session
            .is_some_and(|session| session.callback_button_waiting(chat_id, message_id, &key))
    });
    let icon = button_icon(
        button.icon_custom_emoji_id,
        look.session,
        look.media_roots,
        look.layered,
    );
    let text = crate::ui::emoji_sprites::one_line(&label, px(TEXT))
        .map(IntoElement::into_any_element)
        .unwrap_or_else(|| div().truncate().child(label.clone()).into_any_element());
    let element = Button::new(("rich-button", number))
        .rounded(ButtonRounded::Size(px(HEIGHT / 2.)))
        .h(px(HEIGHT))
        .px(px(PADDING))
        .text_size(px(TEXT))
        .font_semibold()
        .accessibility_label(label)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(fill)
                .foreground(ink)
                .hover(fill)
                .active(fill.blend(gpui_kit::black().opacity(0.12))),
        )
        .bg(fill)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .min_w_0()
                .children(icon)
                .child(text),
        )
        .when(waiting, |this| {
            this.icon(gpui_kit::assets::IconName::LoaderCircle)
        })
        .loading(waiting);
    if !button_is_pressable(&button.kind) {
        return element.disabled(true);
    }
    let button = button.clone();
    element.on_click(cx.listener(move |this, _, window, cx| {
        this.activate_inline_button(chat_id, message_id, &button, None, window, cx);
    }))
}
