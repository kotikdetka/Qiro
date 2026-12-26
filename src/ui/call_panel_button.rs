//! The call window's round buttons (tdesktop `Ui::CallButton`).
#![deny(clippy::indexing_slicing)]

use super::pressable::PressableDiv;
use crate::ui::app_theme::call_chrome;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::time::Duration;

/// One of Telegram's call icons, at the size its mask was drawn for (the
/// 36 px ones carry their own margins).
pub(super) fn ported_icon(name: &'static str) -> Icon {
    let size = match name {
        "call-present" | "call-add-people" | "call-settings" | "call-share" | "call-row-mic"
        | "call-row-mic-off" => 24.,
        "call-raised-hand" => 30.,
        "call-add-member" => 32.,
        _ => 36.,
    };
    Icon::empty()
        .path(format!("icons/{name}.svg"))
        .with_size(px(size))
}

/// One round control: a 44 pt disc and an 11 pt label (tdesktop
/// `CallButton`, 68 × 79).
pub(super) fn call_button(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    style: ButtonLook,
    on_click: impl Fn(&mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let (bg, fg) = match style {
        ButtonLook::Plain => (call_chrome::wash(), call_chrome::text()),
        ButtonLook::Active => (call_chrome::active(), call_chrome::on_active()),
        ButtonLook::Answer => (call_chrome::answer_fill(), white()),
        ButtonLook::Hangup => (call_chrome::hangup_fill(), white()),
    };
    let icon = ported_icon(icon).text_color(fg);
    div()
        .id(id)
        .w(px(68.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .rounded(px(16.))
        .focus_ring_visible(cx.theme())
        .on_click(move |_, _, cx| on_click(cx))
        .child(
            div()
                .size(px(44.))
                .rounded_full()
                .when(style != ButtonLook::Plain, |this| this.bg(bg))
                .flex()
                .items_center()
                .justify_center()
                .hover(|style| style.opacity(0.88))
                .child(icon)
                // The answer button breathes while it rings (tdesktop's
                // outer ring).
                .when(style == ButtonLook::Answer, |this| {
                    let ring = div()
                        .absolute()
                        .inset(px(-6.))
                        .rounded_full()
                        .border_2()
                        .border_color(call_chrome::answer_ring());
                    // Battery and animations: a still ring.
                    let ring = if qiro::power_saving::on(qiro::power_saving::Flag::Calls) {
                        ring.opacity(0.6).into_any_element()
                    } else {
                        ring.with_animation(
                            "answer-pulse",
                            Animation::new(Duration::from_millis(1400))
                                .repeat()
                                .with_easing(pulsating_between(0.2, 1.0)),
                            |ring, delta| ring.opacity(delta),
                        )
                        .into_any_element()
                    };
                    this.relative().child(ring)
                })
                .map(|disc| {
                    // The plain wash becomes glass with glass effects on;
                    // the coloured states keep their fill.
                    if style == ButtonLook::Plain {
                        crate::ui::glass::GlassFill::new(
                            disc,
                            crate::ui::glass::GlassRole::MediaIcon,
                            bg,
                        )
                        .into_any_element()
                    } else {
                        disc.into_any_element()
                    }
                }),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(call_chrome::text())
                .child(label),
        )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ButtonLook {
    Plain,
    /// Switched off (muted mic, camera off look in tdesktop is the
    /// inverse: white disc, dark icon).
    Active,
    Answer,
    Hangup,
}
