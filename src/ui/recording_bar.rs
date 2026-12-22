//! The bar that takes the message field's place while a voice or round
//! video message is recorded (tdesktop `HistoryView::Controls::VoiceRecordBar`):
//! a pulsing dot, the time and a centred Cancel while it records; the bin
//! and an accent pill with the waveform once it is paused. Throwing the
//! recording away asks in a box first.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::confirm_boxes::{Ask, confirm_box};
use super::message_media::waveform_canvas;
use super::shell::{DialogKind, QiroShell};
use super::surface_reveal::{ENTER, SLIDE};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::voice::{RecordBarFacts, RecordControl, format_voice_duration, record_controls};

/// `historyRecordSignalRadius` × 2.
const SIGNAL: f32 = 10.;
/// `historyRecordDurationSkip`.
const DURATION_SKIP: f32 = 12.;
/// `historyRecordWaveformBgMargins` leaves 32 of the 46 px bar.
const PILL_HEIGHT: f32 = 32.;
/// The composer's round Send (`send_button_ui`).
const SEND: f32 = 32.;

impl QiroApp {
    fn recording_paused(&self) -> bool {
        self.recording
            .voice()
            .is_some_and(|capture| capture.is_paused())
    }

    /// The composer's input row while it records: the field stays under the
    /// bar, unseen and read-only, so the composer keeps its height and the
    /// focus that hears Enter and Esc.
    pub(super) fn record_input_row(&self, seat: f32, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("record-input-row")
            .relative()
            .min_h(px(seat))
            .flex()
            .child(self.composer_field(cx).opacity(0.))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .child(self.record_bar(cx)),
            )
            .into_any_element()
    }

    pub(super) fn record_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let video = self.recording.video().is_some();
        let seconds = match (self.recording.video(), self.recording.voice()) {
            (Some(capture), _) => capture.elapsed_secs(),
            (None, Some(capture)) => capture.elapsed_secs(),
            (None, None) => 0,
        };
        let paused = self.recording_paused();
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
        let controls = record_controls(RecordBarFacts {
            video,
            paused,
            once_allowed: !video && self.once_allowed(),
        });
        let mut bar = div()
            .id("voice-record-bar")
            .role(gpui_kit::Role::Group)
            .aria_label(label)
            .w_full()
            .h(px(36.))
            .flex()
            .items_center()
            .gap_1()
            .when(!paused, |bar| bar.child(recording_signal(seconds)));
        for control in controls {
            bar = bar.child(self.record_control(control, paused, seconds, cx));
        }
        // Recording and listening are two faces: each fades in.
        bar.with_animation(
            ("record-bar-in", usize::from(paused)),
            Animation::new(ENTER),
            |bar, shown| bar.opacity(shown),
        )
    }

    fn record_control(
        &self,
        control: RecordControl,
        paused: bool,
        seconds: i32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match control {
            RecordControl::Lock => {
                let locked = self.recording.locked();
                Button::new("lock-record")
                    .icon(IconName::Lock)
                    .ghost()
                    .rounded_full()
                    .selected(locked)
                    .tooltip(if locked {
                        tr(keys::Q_MISC_LOCKED_ESC_WONT_CANCEL_CLICK)
                    } else {
                        tr(keys::Q_MISC_LOCK_HANDS_FREE_RECORDING_ESC)
                    })
                    .accessibility_label(control.label(locked))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_record_lock(cx)))
                    .into_any_element()
            }
            RecordControl::Pause | RecordControl::Resume => Button::new("pause-record")
                .icon(if control == RecordControl::Resume {
                    IconName::Mic
                } else {
                    IconName::Pause
                })
                .ghost()
                .rounded_full()
                .tooltip(control.label(false))
                .accessibility_label(control.label(false))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_record_pause(cx)))
                .into_any_element(),
            RecordControl::Preview => self.record_listen_pill(seconds, cx),
            RecordControl::PlayOnce => {
                let once = self.recording.play_once();
                Button::new("once-record")
                    .ghost()
                    .rounded_full()
                    .tooltip(control.label(once))
                    .accessibility_label(control.label(once))
                    .child(once_badge(once, cx))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_record_once(cx)))
                    .into_any_element()
            }
            RecordControl::Discard if paused => Button::new("cancel-record")
                .icon(IconName::Trash)
                .ghost()
                .rounded_full()
                .tooltip(control.label(false))
                .accessibility_label(control.label(false))
                .on_click(cx.listener(|this, _, _, cx| this.request_discard_recording(cx)))
                .into_any_element(),
            RecordControl::Discard => div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .child(
                    Button::new("cancel-record")
                        .label(tr(keys::CANCEL))
                        .ghost()
                        .rounded_full()
                        .text_color(cx.theme().primary)
                        .font_semibold()
                        .accessibility_label(control.label(false))
                        .on_click(cx.listener(|this, _, _, cx| this.request_discard_recording(cx))),
                )
                .into_any_element(),
            RecordControl::Send => Button::new("send-record")
                .icon(IconName::Send)
                .primary()
                .rounded_full()
                .size(px(SEND))
                .p_0()
                .tooltip(control.label(false))
                .accessibility_label(control.label(false))
                .on_click(cx.listener(|this, _, window, cx| this.send_recording(window, cx)))
                .into_any_element(),
        }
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
        let label = RecordControl::Preview.label(playing);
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
                            .h(px(18.))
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

/// The red dot that breathes (`|sin(t / 400 ms)|`) and the time beside it.
fn recording_signal(seconds: i32) -> impl IntoElement {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(DURATION_SKIP))
        .pl_2()
        .child(
            div()
                .size(px(SIGNAL))
                .rounded_full()
                .bg(super::danger())
                .with_animation(
                    "record-pulse",
                    Animation::new(std::time::Duration::from_millis(1257)).repeat(),
                    |dot, t| dot.opacity(1. - (t * std::f32::consts::PI).sin()),
                ),
        )
        .child(
            div()
                .text_size(px(13.))
                .child(format_voice_duration(seconds)),
        )
}

/// "Play once": a ring with a 1, filled while it is on.
fn once_badge(once: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .size(px(20.))
        .rounded_full()
        .border_2()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.))
        .line_height(px(12.))
        .font_bold()
        .map(|ring| {
            if once {
                ring.border_color(theme.primary)
                    .bg(theme.primary)
                    .text_color(theme.primary_foreground)
            } else {
                ring.border_color(theme.muted_foreground)
                    .text_color(theme.muted_foreground)
            }
        })
        .child("1")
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
