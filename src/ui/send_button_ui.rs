//! The composer's round Send / Record / Save / Schedule / slow-mode button,
//! after Telegram Desktop's `Ui::SendButton`: one 32px button whose glyph
//! cross-fades and scales over 120 ms when the state changes, and which
//! shows the remaining slow-mode time as "m:ss" instead of an icon.
//!
//! The state choice and the timeline live in `qiro::send_button` (unit
//! tested); this file only draws them. The fade is driven by a timestamp and
//! `request_animation_tick`, which stops asking once the fade has settled,
//! so an idle composer causes no redraws.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::recording::RecordMode;
use super::recording_state::CaptureFor;
use crate::ui::composer_sends::SendOnce;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{TestSupportExt, *};
use qiro::lang::{keys, tr};
use qiro::send_button::{
    SendButtonInputs, SendButtonKind, SendMorph, format_slowmode, morph_layers, send_button_kind,
};
use qiro::send_rights::SendKind;
use std::sync::OnceLock;
use std::time::Instant;

/// Diameter of the round button.
const BUTTON_SIZE: f32 = 32.;
/// Glyph size at full scale.
const GLYPH_SIZE: f32 = 16.;
/// The bare mic and camera match the composer's other icons.
const BARE_GLYPH_SIZE: f32 = 24.;
/// The bare plane: its picture has no margins of its own.
const BARE_PLANE_SIZE: f32 = 21.33;
/// A record button whose recording the chat refuses is drawn at this
/// opacity (tdesktop `kForbiddenOpacity`); clicking it says why.
const FORBIDDEN_OPACITY: f32 = 0.5;

/// Milliseconds on a monotonic clock shared by every caller.
fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

impl QiroApp {
    /// What the button should be right now.
    pub(super) fn send_button_kind_now(&self, can_record: bool, sendable: bool) -> SendButtonKind {
        send_button_kind(SendButtonInputs {
            editing: self.chat_ui.is_editing(),
            sendable,
            can_record,
            record_video: self.record_mode() == RecordMode::Video,
            scheduled: !matches!(
                self.pending_send().scheduling,
                qiro::composer::ComposerScheduling::None
            ),
            slow_mode_wait: self.slow_mode_wait_secs(),
        })
    }

    /// tdesktop's `SendButton::State::forbidden`: the button records, and
    /// the chat refuses that kind of recording.
    pub(super) fn record_forbidden(&self, kind: SendButtonKind) -> bool {
        let SendButtonKind::Record { video } = kind else {
            return false;
        };
        let refused = if video {
            SendKind::VideoMessages
        } else {
            SendKind::VoiceMessages
        };
        self.send_denial(refused).is_some()
    }

    /// Same guard as Enter-to-send: text, or attachments without a caption.
    pub(super) fn submit_from_send_button(
        &mut self,
        once: SendOnce,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.submit_rich_draft(once, window, cx) {
            return;
        }
        let text = self.composer.read(cx).value().to_string();
        if !text.trim().is_empty()
            || !self.pending_attachments().is_empty()
            || self.forward_bar_here()
        {
            let markup = self.composer_markup(cx);
            self.submit_composer(markup, once, window, cx);
        }
    }

    /// The button for the composer's input row.
    pub(super) fn composer_send_button(
        &self,
        can_record: bool,
        sendable: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let kind = self.send_button_kind_now(can_record, sendable);
        let wait = self.slow_mode_wait_secs();
        if wait.is_some() {
            // The countdown on the button changes every second, while it
            // is drawn.
            self.request_animation_tick(1, cx);
        }
        let forbidden = self.record_forbidden(kind);

        let now = now_ms();
        let mut morph = self
            .chat_ui
            .send_morph
            .get()
            .unwrap_or(SendMorph::new(kind));
        morph.set(kind, now);
        self.chat_ui.send_morph.set(Some(morph));
        let progress = morph.progress(now);
        let animating = morph.is_animating(now);
        if animating {
            self.request_animation_tick(60, cx);
        }

        let bare = self.bare_send_button();
        let theme = cx.theme();
        let primary = theme.primary;
        let fill = |k: SendButtonKind| if k.filled() { 1.0_f32 } else { 0.0 };
        let fill_alpha =
            fill(morph.source()) + (fill(morph.target()) - fill(morph.source())) * progress;
        let (hover, active) = if kind.filled() {
            (theme.primary_hover, theme.primary_active)
        } else {
            // The mic keeps its look under the pointer (user's call).
            (theme.transparent, theme.transparent)
        };
        let variant = ButtonCustomVariant::new(cx)
            .color(primary.opacity(fill_alpha))
            .foreground(if kind.filled() {
                theme.primary_foreground
            } else {
                crate::ui::chat_theme::text_faint().into()
            })
            .hover(hover)
            .active(active);

        // The glyphs: during the fade both are drawn on top of each other.
        let (outgoing, incoming) = morph_layers(progress);
        let glyphs = div()
            .relative()
            .size_full()
            .when(forbidden, |glyphs| glyphs.opacity(FORBIDDEN_OPACITY))
            .when(animating, |glyphs| {
                glyphs.child(glyph_layer(morph.source(), wait, outgoing, bare, cx))
            })
            .child(glyph_layer(morph.target(), wait, incoming, bare, cx));

        let button = Button::new("composer-send")
            // `custom` washes its fill out 20%, so only the fade itself uses
            // it; settled states use the kit's own solid variants.
            .when(animating && !bare, |b| b.custom(variant))
            .when(!animating && !bare && kind.filled(), |b| b.primary())
            .when(bare || (!animating && !kind.filled()), |b| b.ghost())
            .rounded_full()
            .w(px(BUTTON_SIZE))
            .h(px(BUTTON_SIZE))
            .p_0()
            .tooltip(kind.tooltip(wait))
            .accessibility_label(match kind {
                SendButtonKind::Send => tr(keys::CONTEXT_SEND_MESSAGE),
                SendButtonKind::Save => tr(keys::Q_MONEY_SAVE_MESSAGE),
                SendButtonKind::Schedule => tr(keys::Q_MONEY_SCHEDULE_MESSAGE),
                SendButtonKind::Slowmode => tr(keys::Q_MONEY_SLOW_MODE),
                SendButtonKind::Record { .. } => tr(keys::Q_MONEY_RECORD),
            })
            .child(glyphs)
            .on_click(cx.listener(move |this, event, window, cx| {
                if kind.submits() {
                    this.submit_from_send_button(SendOnce::default(), window, cx);
                } else if matches!(event, ClickEvent::Keyboard(_)) {
                    this.start_recording(cx);
                }
            }));

        if kind.has_send_menu() {
            // Right-click: send options (silent, schedule, link preview)
            // and, in a chat with a user, the effect picker
            // (`send_effects`).
            div()
                .id("composer-send-wrap")
                .test_support()
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_send_menu(event.position, sendable, window, cx);
                    }),
                )
                .child(button)
                // The send box draws the menu while it holds the tray.
                .children(
                    (!self.send_box_shown())
                        .then(|| self.send_menu_overlay(cx))
                        .flatten(),
                )
                .into_any_element()
        } else if !kind.submits() {
            // Held, it records; a click or right-click flips audio/video
            // (`record_press.rs`).
            div()
                .id("record-mode-wrap")
                .debug_selector(|| "record-mode-wrap".into())
                .relative()
                .capture_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    if event.button == MouseButton::Left {
                        this.press_record(CaptureFor::Message, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| this.toggle_record_mode(cx)),
                )
                .child(button)
                .children(self.record_press_watch(CaptureFor::Message, cx))
                .into_any_element()
        } else {
            // Save and the slow-mode counter have no options menu.
            div()
                .id("composer-send-wrap")
                .child(button)
                .into_any_element()
        }
    }
}

/// One glyph centered in the button, at `(opacity, scale)`.
fn glyph_layer(
    kind: SendButtonKind,
    wait: Option<u64>,
    (opacity, scale): (f32, f32),
    bare: bool,
    cx: &App,
) -> impl IntoElement {
    let layer = || {
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .opacity(opacity)
    };
    let glyph = if matches!(kind, SendButtonKind::Record { .. }) {
        BARE_GLYPH_SIZE
    } else if bare && matches!(kind, SendButtonKind::Send) {
        BARE_PLANE_SIZE
    } else {
        GLYPH_SIZE
    };
    let size = px(glyph * scale);
    let color = if kind.filled() && bare {
        cx.theme().primary
    } else if kind.filled() {
        cx.theme().primary_foreground
    } else {
        crate::ui::chat_theme::text_faint().into()
    };
    let icon = |name| layer().child(Icon::new(name).size(size).text_color(color));
    let record =
        |path: &'static str| layer().child(Icon::empty().path(path).size(size).text_color(color));
    match kind {
        SendButtonKind::Send => icon(gpui_kit::assets::IconName::Send),
        SendButtonKind::Save => icon(gpui_kit::assets::IconName::Check),
        SendButtonKind::Schedule => icon(gpui_kit::assets::IconName::Clock),
        SendButtonKind::Record { video: false } => record("icons/record-mic.svg"),
        SendButtonKind::Record { video: true } => record("icons/record-round.svg"),
        SendButtonKind::Slowmode => layer().child(
            div()
                .text_size(px(11. * scale))
                .text_color(color)
                .child(format_slowmode(wait.unwrap_or(0))),
        ),
    }
}
