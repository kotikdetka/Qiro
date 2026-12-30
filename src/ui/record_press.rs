//! Holding the record button (tdesktop `VoiceRecordBar`): held, it records
//! until it is let go, which sends the recording, or drops it when the
//! pointer left the field. Dragged up to the lock, it records on without
//! the hand. A click only switches between voice and video messages.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::recording_state::{CaptureFor, RecordingUi};
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::send_button::SendButtonKind;
use std::time::{Duration, Instant};

/// A press starts recording once it was held this long.
const HOLD: Duration = Duration::from_millis(120);
/// A press let go before this was a click.
const CLICK: Duration = Duration::from_millis(320);
/// The round button of the bar: its centre, from the bar's right bottom
/// corner, and how far a pointer still is on it.
pub(super) const CENTRE: (f32, f32) = (16., 18.);
const ON_BUTTON: f32 = 37.;
/// The top edge of the button at rest, and the way from there to the lock.
const BUTTON_TOP: f32 = 23.;
const LOCK_WAY: f32 = 133.;

/// Where a held press has got to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Reach {
    pub(super) in_field: bool,
    /// 0 at the button, 1 at the lock.
    pub(super) lock: f32,
}

/// When the button went down, on which field and in which window.
#[derive(Clone, Copy)]
pub(super) struct Press {
    since: Instant,
    purpose: CaptureFor,
    window: Option<ChatId>,
}

/// The mouse button on the record button.
pub(super) enum RecordPress {
    /// Not pressed: a recording that runs is hands-free.
    Up,
    /// Down; `_start` begins the recording unless it is let go first.
    Waiting { press: Press, _start: Task<()> },
    /// Down, with a recording starting or running.
    Held { press: Press, reach: Reach },
}

impl RecordingUi {
    /// The press holding the recording, if one does.
    pub(super) fn held(&self) -> Option<Reach> {
        match &self.press {
            RecordPress::Held { reach, .. } if self.busy() => Some(*reach),
            _ => None,
        }
    }

    pub(super) fn lift_press(&mut self) {
        self.press = RecordPress::Up;
    }

    fn pressed_in(&self, purpose: CaptureFor, window: Option<ChatId>) -> bool {
        match &self.press {
            RecordPress::Up => false,
            RecordPress::Waiting { press, .. } | RecordPress::Held { press, .. } => {
                (press.purpose, press.window) == (purpose, window)
            }
        }
    }
}

/// Where the pointer is for a bar with these bounds.
fn reach(bar: Bounds<Pixels>, pointer: Point<Pixels>) -> Reach {
    let centre = point(bar.right() - px(CENTRE.0), bar.bottom() - px(CENTRE.1));
    let away = pointer - centre;
    let distance = f32::from(away.x).hypot(f32::from(away.y));
    Reach {
        in_field: bar.contains(&pointer) || distance <= ON_BUTTON,
        lock: ((-f32::from(away.y) - BUTTON_TOP) / LOCK_WAY).clamp(0., 1.),
    }
}

impl QiroApp {
    /// The left button went down on the mic of the composer or of a story's
    /// reply field.
    pub(super) fn press_record(&mut self, purpose: CaptureFor, cx: &mut Context<Self>) {
        if self.recording_busy() {
            return;
        }
        let video = self.record_mode() == super::recording::RecordMode::Video;
        if purpose == CaptureFor::Message && self.record_forbidden(SendButtonKind::Record { video })
        {
            // Says why the chat does not take it.
            self.start_recording(cx);
            return;
        }
        let press = Press {
            since: cx.background_executor().now(),
            purpose,
            window: self.windows.scope,
        };
        let start = self.spawn_scoped(cx, async move |this, cx| {
            cx.background_executor().timer(HOLD).await;
            let _ = this.update(cx, |this, cx| {
                match purpose {
                    CaptureFor::Message => this.start_recording(cx),
                    CaptureFor::StoryReply => {
                        this.open_story_reply(cx);
                        this.start_story_reply_recording(cx);
                    }
                }
                this.recording.press = if this.recording.busy() {
                    RecordPress::Held {
                        press,
                        reach: Reach {
                            in_field: true,
                            lock: 0.,
                        },
                    }
                } else {
                    RecordPress::Up
                };
                cx.notify();
            });
        });
        self.recording.press = RecordPress::Waiting {
            press,
            _start: start,
        };
        cx.notify();
    }

    fn move_record_press(
        &mut self,
        bar: Bounds<Pixels>,
        event: &MouseMoveEvent,
        cx: &mut Context<Self>,
    ) {
        // The button came up where the app could not see it: what records
        // goes on without the hand.
        if event.pressed_button != Some(MouseButton::Left) {
            self.recording.lift_press();
            cx.notify();
            return;
        }
        if !self.recording.active() {
            return;
        }
        let at = reach(bar, event.position);
        if let RecordPress::Held { reach, .. } = &mut self.recording.press
            && *reach != at
        {
            *reach = at;
            if at.lock >= 1. {
                self.recording.lift_press();
            }
            cx.notify();
        }
    }

    fn release_record_press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        match std::mem::replace(&mut self.recording.press, RecordPress::Up) {
            RecordPress::Up => return,
            RecordPress::Waiting { .. } => self.toggle_record_mode(cx),
            // The system asks for the microphone: the answer starts it.
            RecordPress::Held { .. } if self.recording.asking() => {}
            RecordPress::Held { press, reach } => {
                let click = now.saturating_duration_since(press.since) < CLICK;
                if click || self.recording.starting() {
                    if self.recording.busy() {
                        self.cancel_recording(cx);
                    }
                    if click {
                        self.toggle_record_mode(cx);
                    }
                } else if self.recording.active() {
                    if reach.in_field {
                        self.send_recording(window, cx);
                    } else {
                        self.cancel_recording(cx);
                    }
                }
            }
        }
        cx.notify();
    }

    /// Follows the pressed button wherever the pointer goes, over the
    /// button or the bar this is laid on; nothing while it is up.
    pub(super) fn record_press_watch(
        &self,
        purpose: CaptureFor,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if !self.recording.pressed_in(purpose, self.windows.scope) {
            return None;
        }
        let app = cx.weak_entity();
        Some(
            canvas(
                |_, _, _| (),
                move |bar, (), window, _| {
                    let moved = app.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            let _ =
                                moved.update(cx, |this, cx| this.move_record_press(bar, event, cx));
                        }
                    });
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                            let _ =
                                app.update(cx, |this, cx| this.release_record_press(window, cx));
                        }
                    });
                },
            )
            .absolute()
            .inset_0()
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{BUTTON_TOP, Bounds, LOCK_WAY, Reach, point, px, reach, size};

    fn at(x: f32, y: f32) -> Reach {
        let bar = Bounds::new(point(px(0.), px(200.)), size(px(400.), px(36.)));
        reach(bar, point(px(x), px(y)))
    }

    #[test]
    fn the_field_and_the_button_keep_the_recording() {
        assert!(at(10., 210.).in_field);
        assert!(at(410., 195.).in_field, "over the button, past the field");
        assert!(!at(200., 150.).in_field);
    }

    #[test]
    fn the_lock_is_reached_going_up() {
        assert_eq!(at(384., 218.).lock, 0.);
        assert_eq!(at(384., 218. - BUTTON_TOP - LOCK_WAY / 2.).lock, 0.5);
        assert_eq!(at(384., 0.).lock, 1.);
        assert_eq!(at(384., 300.).lock, 0.);
    }
}
