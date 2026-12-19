//! Batch 4: online presence. The window reports its last input to a
//! process-wide clock (an invisible canvas listening to mouse, scroll and
//! key events); the poll loop turns "window active and not idle"
//! (`qiro::presence`, tdesktop's `updateOnline`) into TDLib's `online`
//! option, sent only when it changes.
//!
//! The OS idle time is not used: while this window is active it receives
//! all of the user's input, so in-window input is the same signal on
//! macOS, Windows and Linux, without a per-platform backend.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::*;
use qiro::presence::should_be_online;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

fn epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// Milliseconds since `epoch()` of the last input; the app start counts
/// as input.
static LAST_INPUT_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    epoch().elapsed().as_millis() as u64
}

/// Record user input now.
pub(super) fn note_input() {
    LAST_INPUT_MS.store(now_ms(), Ordering::Relaxed);
}

/// Milliseconds since the last input.
pub(super) fn idle_ms() -> u64 {
    now_ms().saturating_sub(LAST_INPUT_MS.load(Ordering::Relaxed))
}

/// Input from the user.
fn note_real_input() {
    note_input();
}

/// An invisible element that notes every mouse move, press, scroll and
/// key press in the window. Capture phase, so nothing that handles an
/// event can hide it.
pub(super) fn input_probe() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |_, _, window, _| {
            window.on_mouse_event(|_event: &MouseMoveEvent, phase, _window, _| {
                if phase == DispatchPhase::Capture {
                    note_real_input();
                }
            });
            window.on_mouse_event(|_: &MouseDownEvent, phase, _window, _| {
                if phase == DispatchPhase::Capture {
                    note_real_input();
                }
            });
            window.on_mouse_event(|_: &ScrollEvent, phase, _window, _| {
                if phase == DispatchPhase::Capture {
                    note_real_input();
                }
            });
            window.on_key_event(|_: &KeyDownEvent, phase, _window, _| {
                if phase == DispatchPhase::Capture {
                    note_real_input();
                }
            });
        },
    )
    .absolute()
    .size_0()
}

impl QiroApp {
    /// Send `online` when "window active and not idle" changed. Restarts
    /// of the connection (auth not Ready) forget what was sent.
    pub(super) fn sync_presence(&mut self) {
        let active = self.frame.window_active.get();
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if !matches!(
            live.driver.session.auth,
            qiro::telegram::envelope::AuthorizationState::Ready
        ) {
            self.connection.presence.reset();
            return;
        }
        // A locked window is not in use: offline until unlocked.
        // Ghost keeps the account offline.
        let desired = !qiro::extras::hides_online()
            && should_be_online(active && !self.account.passcode.is_locked(), idle_ms());
        if let Some(value) = self.screen.connection.presence.next(desired)
            && live.driver.set_online(value).is_err()
        {
            self.connection.presence.reset();
        }
    }
}
