//! QIRO: how many popups each window has closed, so the app can fade the
//! frame before a closing out over the one after it (`ui/layer_fade.rs`).
//! A popup opens with a motion of its own; it has none to leave with.

use gpui::{App, Global, Window, WindowId};
use std::collections::HashMap;

/// The count per window. Observe it to hear of a closing.
#[derive(Default)]
pub struct PopupsClosed(HashMap<WindowId, u64>);

impl Global for PopupsClosed {}

impl PopupsClosed {
    /// A popup of `window` closed.
    pub fn note(window: &Window, cx: &mut App) {
        let id = window.window_handle().window_id();
        let count = cx.default_global::<Self>().0.entry(id).or_default();
        *count = count.wrapping_add(1);
    }

    /// How many have closed in `window`.
    pub fn count(window: &Window, cx: &App) -> u64 {
        cx.try_global::<Self>()
            .and_then(|all| all.0.get(&window.window_handle().window_id()).copied())
            .unwrap_or_default()
    }
}
