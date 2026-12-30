#![deny(clippy::indexing_slicing)]
use super::*;
use gpui_kit::component::slider::SliderState;
use gpui_kit::*;
/// Which kind of track the shared in-process player is playing (Phase 4.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaybackKind {
    Voice,
    Audio,
}
/// Seek-bar view model for one audio/voice history row (Phase 4.6).
#[derive(Clone)]
pub(crate) struct SeekBarView {
    /// Interactive slider entity — `Some` only on the active (playing or
    /// paused) row. Inactive rows render a static bar instead.
    pub(crate) slider: Option<Entity<SliderState>>,
    /// The file the active track plays, when the message holds several.
    pub(crate) file: Option<qiro::ids::FileId>,
    /// Seconds shown in the time label and as bar fill: live elapsed, scrub
    /// preview, paused offset, or the remembered position for inactive rows.
    pub(crate) display_secs: f64,
    /// Total track length in seconds (TDLib `duration`; the active track's
    /// own once its file is open).
    pub(crate) duration_secs: f64,
    /// True while the active row's player is running or starting (vs
    /// paused).
    pub(crate) is_playing: bool,
    /// MED1: honest playback error for the active row, if any.
    pub(crate) error: Option<String>,
    /// The pointer's fraction over the active row's scrubber.
    pub(crate) hover: Option<f32>,
    /// True while the seek slider is dragged (`display_secs` is the preview).
    pub(crate) dragging: bool,
}
impl SeekBarView {
    /// A track that does not play.
    pub(crate) fn idle(duration_secs: f64) -> Self {
        Self {
            slider: None,
            file: None,
            display_secs: 0.0,
            duration_secs,
            is_playing: false,
            error: None,
            hover: None,
            dragging: false,
        }
    }

    pub(crate) fn fraction(&self) -> f64 {
        if self.duration_secs <= 0.0 {
            return 0.0;
        }
        (self.display_secs / self.duration_secs).clamp(0.0, 1.0)
    }

    /// Seconds for the time label: the time under the pointer while it
    /// hovers (tdesktop shows the hover time), else `display_secs`.
    pub(crate) fn label_secs(&self) -> f64 {
        match self.hover.filter(|_| !self.dragging) {
            Some(at) => f64::from(at.clamp(0.0, 1.0)) * self.duration_secs.max(0.0),
            None => self.display_secs,
        }
    }
}
/// MED1: the honest playback error line of an active voice/audio row. Speed
/// and sound are in the top player bar only, as in Telegram Desktop.
pub(crate) fn row_playback_error(seek: &SeekBarView) -> Option<AnyElement> {
    let error = seek.error.clone()?;
    Some(
        div()
            .text_xs()
            .text_color(danger_bright())
            .child(error)
            .into_any_element(),
    )
}
