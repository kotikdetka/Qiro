//! The bar that takes the message field's place while a voice or round
//! video message is recorded (tdesktop `HistoryView::Controls::VoiceRecordBar`):
//! a pulsing dot and the time to a tenth, with how to cancel beside them
//! while the button is held and Cancel once it is locked; the bin and an
//! accent pill with the waveform once it is paused. The round button and
//! what stands above it are `record_button.rs` and `record_lock.rs`.
//! Cancel asks in a box first.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::confirm_boxes::{Ask, confirm_box};
use super::message_media::waveform_canvas;
use super::shell::{DialogKind, QiroShell};
use super::story_viewer::chrome;
use super::surface_reveal::{ENTER, SLIDE};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::voice::format_voice_duration;
use std::time::Duration;

/// `historyRecordSignalRadius` × 2.
const SIGNAL: f32 = 10.;
/// `historyRecordDurationSkip`.
const DURATION_SKIP: f32 = 12.;
/// `historyRecordWaveformBgMargins` leaves 32 of the 46 px bar.
const PILL_HEIGHT: f32 = 32.;
/// The composer's round Send (`send_button_ui`), and its bare plane.
const SEND: f32 = 32.;
const PLANE: f32 = 21.33;
const BIN: f32 = 36.;
const BAR: f32 = 36.;
/// Room for "00:00,0", so what is beside it stays put.
const TIME_WIDTH: f32 = 56.;

impl QiroApp {
    fn recording_paused(&self) -> bool {
        self.recording
            .voice()
            .is_some_and(|capture| capture.is_paused())
    }

    /// The composer's input row while it records: the field stays under the
    /// bar, unseen and read-only, so the composer keeps its height and the
    /// focus that hears Enter and Esc.
    /// Split, it is one pill the size of the field and its buttons.
    pub(super) fn record_input_row(
        &self,
        split: bool,
        seat: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let seat = if split {
            super::chrome::EXTRAS_COMPOSER_SIDE
        } else {
            seat
        };
        let (left, right) = if split { (14., 4.) } else { (0., 0.) };
        div()
            .id("record-input-row")
            .relative()
            .min_h(px(seat))
            .flex()
            .items_center()
            .when(split, |row| {
                row.rounded(px(super::chrome::EXTRAS_BAR_RADIUS))
                    .bg(cx.theme().sidebar)
            })
            .child(self.composer_field(cx).opacity(0.))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    // The bar's centre is the one-line field's.
                    .bottom(px((seat - BAR) / 2.))
                    .pl(px(left))
                    .pr(px(right))
                    .occlude()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .child(self.record_row(cx)),
            )
            .into_any_element()
    }

    /// The bar with the round button and the buttons above it, which stand
    /// out of it.
    pub(super) fn record_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let paused = self.recording_paused();
        let motion = if paused {
            self.record_motion_ended()
        } else {
            self.record_motion(cx)
        };
        div()
            .relative()
            .w_full()
            .h(px(BAR))
            .child(self.record_bar(paused, cx))
            .children(self.record_side(motion, paused, cx))
            .children((!paused).then(|| self.record_circle(motion, cx)))
            .children(
                self.recording
                    .purpose()
                    .and_then(|purpose| self.record_press_watch(purpose, cx)),
            )
            .into_any_element()
    }

    fn record_bar(&self, paused: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let video = self.recording.video().is_some();
        let elapsed = match (self.recording.video(), self.recording.voice()) {
            (Some(capture), _) => capture.elapsed(),
            (None, Some(capture)) => capture.elapsed(),
            (None, None) => Duration::ZERO,
        };
        let seconds = elapsed.as_secs().min(u64::from(i32::MAX as u32)) as i32;
        let label = format!(
            "{} {} {}",
            if paused {
                tr(keys::Q_MISC_PAUSED_2)
            } else {
                tr(keys::Q_MISC_RECORDING)
            },
            if video {
                tr(keys::Q_MISC_VIDEO_MESSAGE)
            } else {
                tr(keys::Q_MISC_VOICE_MESSAGE)
            },
            format_voice_duration(seconds),
        );
        let over_story = self.record_over_story();
        let bar = div()
            .id("voice-record-bar")
            .role(gpui_kit::Role::Group)
            .aria_label(label)
            .size_full()
            .flex()
            .items_center()
            .gap_1()
            .when(over_story, |bar| bar.text_color(chrome::fg()));
        let bar = if paused {
            bar.child(
                Button::new("cancel-record")
                    .icon(Icon::empty().path("icons/record-bin.svg").size(px(24.)))
                    .map(|button| {
                        if over_story {
                            button.custom(chrome::ghost(cx))
                        } else {
                            button.ghost()
                        }
                    })
                    .rounded_full()
                    .size(px(BIN))
                    .p_0()
                    .tooltip(tr(keys::Q_CORE_DELETE_RECORDING))
                    .accessibility_label(tr(keys::Q_CORE_DELETE_RECORDING))
                    .on_click(cx.listener(|this, _, _, cx| this.request_discard_recording(cx))),
            )
            .child(self.record_listen_pill(seconds, cx))
            .child(self.record_send_button(cx))
        } else {
            bar.child(recording_signal(elapsed))
                .child(self.record_middle(cx))
        };
        // Recording and listening are two faces: each fades in.
        bar.with_animation(
            ("record-bar-in", usize::from(paused)),
            Animation::new(ENTER),
            |bar, shown| bar.opacity(shown),
        )
    }

    /// How to drop a held recording, or Cancel once it is locked.
    fn record_middle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let held = self.recording.held();
        let (accent, muted) = (cx.theme().primary, self.record_muted(cx));
        let middle = div()
            .flex_1()
            .min_w_0()
            // Clear of the round button.
            .pr(px(TIME_WIDTH))
            .flex()
            .justify_center();
        let middle = match held {
            Some(reach) => middle.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .text_color(if reach.in_field { muted } else { accent })
                    .child(match self.recording.purpose() {
                        Some(super::recording_state::CaptureFor::StoryReply) => {
                            tr(keys::RECORD_CANCEL_STORIES)
                        }
                        _ => tr(keys::RECORD_CANCEL),
                    }),
            ),
            None => middle.child(
                Button::new("cancel-record")
                    .label(tr(keys::CANCEL))
                    .ghost()
                    .rounded_full()
                    .text_color(accent)
                    .font_semibold()
                    .accessibility_label(tr(keys::Q_CORE_DELETE_RECORDING))
                    .on_click(cx.listener(|this, _, _, cx| this.request_discard_recording(cx))),
            ),
        };
        middle.with_animation(
            ("record-middle-in", usize::from(held.is_some())),
            Animation::new(SLIDE),
            |middle, shown| middle.opacity(shown),
        )
    }

    /// Send for a paused recording: the composer's own button.
    fn record_send_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let label = tr(keys::Q_CORE_SEND_RECORDING);
        let accent = cx.theme().primary;
        let plane = |size| Icon::new(IconName::Send).size(px(size));
        Button::new("send-record")
            .map(|button| {
                if self.bare_send_button() {
                    button.ghost().icon(plane(PLANE).text_color(accent))
                } else {
                    button.primary().icon(plane(16.))
                }
            })
            .rounded_full()
            .size(px(SEND))
            .p_0()
            .tooltip(label)
            .accessibility_label(label)
            .on_click(cx.listener(|this, _, window, cx| this.send_recording(window, cx)))
    }

    /// What was recorded, to listen to: the waveform on an accent pill, lit
    /// up to the playhead, with play and the time in its middle.
    fn record_listen_pill(&self, seconds: i32, cx: &mut Context<Self>) -> AnyElement {
        let bars = self
            .recording
            .voice()
            .map(|capture| capture.live_bars())
            .unwrap_or_default();
        let clock = self.recording.preview();
        let playing = clock.is_some_and(|clock| clock.is_playing());
        let (shown, lit) = clock.map_or((seconds, 1.), |clock| {
            (clock.elapsed_secs().floor() as i32, clock.fraction() as f32)
        });
        let theme = cx.theme();
        let (accent, on_accent) = (theme.primary, theme.primary_foreground);
        let label = if playing {
            tr(keys::Q_CORE_PAUSE_PLAYBACK)
        } else {
            tr(keys::Q_CORE_PLAY_RECORDING)
        };
        div()
            .flex_1()
            .min_w_0()
            .h(px(PILL_HEIGHT))
            .px_3()
            .relative()
            .flex()
            .items_center()
            .rounded_full()
            .bg(accent)
            .child(waveform_canvas(bars, on_accent, lit))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("record-preview")
                            .role(gpui_kit::Role::Button)
                            .aria_label(label)
                            .h(px(PILL_HEIGHT))
                            .px_1()
                            .gap(px(2.))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(accent)
                            .text_color(on_accent)
                            .text_xs()
                            .font_semibold()
                            .child(
                                Icon::new(if playing {
                                    IconName::Pause
                                } else {
                                    IconName::Play
                                })
                                .size(px(12.)),
                            )
                            .child(format_voice_duration(shown))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_record_preview(cx))),
                    ),
            )
            // The playhead moves with the frame clock.
            .when(playing, |pill| {
                pill.child(
                    canvas(
                        |_, _, _| (),
                        |_, _, window, _| window.request_animation_frame(),
                    )
                    .absolute()
                    .size_0(),
                )
            })
            .into_any_element()
    }

    fn build_discard_recording_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let this = app.read(cx);
        let text = match (this.recording.video().is_some(), this.recording_paused()) {
            (true, _) => keys::RECORD_LOCK_CANCEL_SURE_ROUND,
            (false, true) => keys::RECORD_LISTEN_CANCEL_SURE,
            (false, false) => keys::RECORD_LOCK_CANCEL_SURE,
        };
        confirm_box(
            app,
            shell,
            dialog,
            DialogKind::DiscardRecording,
            Ask {
                title: tr(keys::Q_CORE_DELETE_RECORDING).into(),
                text: tr(text).into(),
                confirm: tr(keys::RECORD_LOCK_DISCARD).into(),
            },
            (Self::keep_recording, Self::confirm_discard_recording),
            cx,
        )
    }
}

/// The input row coming back after a recording (and the first time it is
/// drawn) fades in like the bar did.
pub(super) fn input_row_in(row: Stateful<Div>) -> AnyElement {
    row.with_animation(
        "composer-input-row-in",
        Animation::new(SLIDE),
        |row, shown| row.opacity(shown),
    )
    .into_any_element()
}

/// "00:02,5", as tdesktop's `FormatVoiceDuration`.
fn record_time(elapsed: Duration, mark: char) -> String {
    let (seconds, tenth) = (elapsed.as_secs(), elapsed.subsec_millis() / 100);
    format!("{:02}:{:02}{mark}{tenth}", seconds / 60, seconds % 60)
}

/// The red dot that breathes (`|sin(t / 400 ms)|`) and the time beside it.
fn recording_signal(elapsed: Duration) -> impl IntoElement {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(DURATION_SKIP))
        .child(
            div()
                .size(px(SIGNAL))
                .rounded_full()
                .bg(super::danger())
                .with_animation(
                    "record-pulse",
                    Animation::new(Duration::from_millis(1257)).repeat(),
                    |dot, t| dot.opacity(1. - (t * std::f32::consts::PI).sin()),
                ),
        )
        .child(
            div()
                .w(px(TIME_WIDTH))
                .whitespace_nowrap()
                .text_size(px(13.))
                .child(record_time(elapsed, qiro::lang::decimal_mark())),
        )
}

crate::ui::shell::register_dialogs! {
    /// "Do you want to stop recording and discard your voice message?"
    DiscardRecording => DialogSpec::new(
        2952,
        |app| app.recording.discard_confirming(),
        QiroApp::build_discard_recording_dialog,
    )
    .close(|app, _, cx| app.keep_recording(cx)),
}

#[cfg(test)]
mod tests {
    use super::{Duration, record_time};

    #[test]
    fn the_time_counts_tenths() {
        let at = |ms| record_time(Duration::from_millis(ms), ',');
        assert_eq!(at(0), "00:00,0");
        assert_eq!(at(2_599), "00:02,5");
        assert_eq!(at(754_000), "12:34,0");
    }
}
