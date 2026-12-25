//! The TON and Star glyphs of the revenue screens (tdesktop
//! `Ui::Earn::IconCurrencyColored` and the credits star), the gem
//! in the text's colour, the star in its own gold.

use gpui_kit::component::*;
use gpui_kit::*;

pub(in crate::ui) use gpui_kit::component::star_text::{
    split_stars, star_icon, star_layer, star_text,
};

/// tdesktop's Stars gold (`creditsBg1`).
pub(in crate::ui) const STAR_GOLD: u32 = 0xF7A21F;

/// An inline TON glyph `size` pixels tall in `color`.
pub(in crate::ui) fn ton_icon(size: f32, color: Hsla) -> AnyElement {
    Icon::empty()
        .path("icons/ton-gem.svg")
        .size(px(size))
        .flex_none()
        .text_color(color)
        .into_any_element()
}

/// A Stars amount: the gold Star `size` pixels tall before `text`, as
/// Telegram writes every Stars price, balance and reaction count.
pub(in crate::ui) fn stars_label(size: f32, text: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px((size * 0.25).max(2.)))
        .child(star_icon(size))
        .child(text)
}
