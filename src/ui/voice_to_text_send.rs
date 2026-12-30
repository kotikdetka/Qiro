//! A voice message sent as text: what was recorded is recognized on this
//! device (`qiro::speech`) and put into the message field, to be read over
//! and sent.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::audio::{CancelOnDrop, speech_sound};
use super::recording_state::CaptureFor;
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Whether the recording is being turned into text. The recording holds
/// it: whatever ends or resumes the recording stops the listening.
#[derive(Default)]
pub(super) enum Wording {
    #[default]
    Voice,
    Listening {
        _cancel: CancelOnDrop,
        _task: Task<()>,
    },
}

impl QiroApp {
    pub(super) fn record_listening(&self) -> bool {
        self.recording
            .capture()
            .is_some_and(|capture| matches!(capture.wording, Wording::Listening { .. }))
    }

    pub(super) fn stop_wording(&mut self) {
        if let Some(capture) = self.recording.capture_mut() {
            capture.wording = Wording::Voice;
        }
    }

    /// Stop recording and listen to what was said.
    pub(super) fn record_to_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.record_listening() {
            return;
        }
        let Some(voice) = self.recording.voice_mut() else {
            return;
        };
        voice.pause();
        let file = voice.paused_file();
        self.sync_voice_action();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let task = self.spawn_scoped_in(window, cx, async move |this, cx| {
            let text = cx
                .background_spawn(async move {
                    let path = file?.wait()?;
                    let sound = speech_sound(&path, qiro::state::MAX_VOICE_SECS, &stop)?;
                    qiro::speech::voice(&sound, &stop)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.record_heard(text.unwrap_or_default(), window, cx);
            });
        });
        if let Some(capture) = self.recording.capture_mut() {
            capture.wording = Wording::Listening {
                _cancel: CancelOnDrop(cancelled),
                _task: task,
            };
        }
        cx.notify();
    }

    /// The words of the recording: they take its place in the field. With
    /// none, the recording stays as it is.
    pub(super) fn record_heard(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop_wording();
        let text = text.trim().to_string();
        if text.is_empty() {
            self.set_note(StatusNote::error(tr(keys::Q_MISC_RECORD_NO_WORDS)));
            cx.notify();
            return;
        }
        let input = match self.recording.purpose() {
            Some(CaptureFor::Message) => self.composer.clone(),
            Some(CaptureFor::StoryReply) => self.stories.reply_input.clone(),
            None => return,
        };
        self.stop_record_preview();
        if let Some(media) = self.recording.take() {
            cx.background_spawn(async move { media.discard() }).detach();
        }
        self.sync_voice_action();
        input.update(cx, |input, cx| {
            input.replace(text, window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }
}
