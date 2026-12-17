#![deny(clippy::indexing_slicing)]
use super::app::QiroApp;
use super::*;
use gpui_kit::component::slider::SliderState;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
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
    /// Seconds shown in the time label and as bar fill: live elapsed, scrub
    /// preview, paused offset, or the remembered position for inactive rows.
    pub(crate) display_secs: f64,
    /// Total track length in seconds (TDLib `duration`).
    pub(crate) duration_secs: f64,
    /// True while the active row's player is running or starting (vs
    /// paused).
    pub(crate) is_playing: bool,
    /// MED1: current playback speed (for the speed button on active rows).
    pub(crate) speed: f64,
    /// MED1: true when the shared playback volume is muted.
    pub(crate) muted: bool,
    /// MED1: honest playback error for the active row, if any.
    pub(crate) error: Option<String>,
    /// The pointer's fraction over the active row's scrubber.
    pub(crate) hover: Option<f32>,
    /// True while the seek slider is dragged (`display_secs` is the preview).
    pub(crate) dragging: bool,
}
impl SeekBarView {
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
/// MED1: speed + mute buttons and the honest playback error line for an
/// active voice/audio row. `kind` disambiguates the button ids.
pub(crate) fn row_playback_controls(
    row_key: u64,
    kind: &str,
    seek: &SeekBarView,
    accent: Hsla,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    // Small tinted pills (Telegram): the speed as text, sound as an icon.
    let pill = |id: SharedString, label: &str| {
        div()
            .id(id)
            .h(px(24.))
            .min_w(px(32.))
            .px_2()
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .rounded_full()
            .bg(accent.opacity(0.14))
            .text_color(accent)
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .role(gpui_kit::Role::Button)
            .aria_label(label.to_string())
            .tab_index(0)
            .hover(|this| this.bg(accent.opacity(0.22)))
    };
    let mute_label = if seek.muted {
        tr(keys::Q_AV_UNMUTE)
    } else {
        tr(keys::GROUP_CALL_CONTEXT_MUTE)
    };
    let speed = QiroApp::speed_label(seek.speed);
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .child(
            pill(
                SharedString::from(format!("{kind}-speed-{row_key}")),
                &speed,
            )
            .child(speed.clone())
            .on_click(cx.listener(|this, _, _, cx| {
                this.cycle_playback_speed(cx);
            })),
        )
        .child(
            pill(
                SharedString::from(format!("{kind}-mute-{row_key}")),
                mute_label,
            )
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(mute_label).build(window, cx)
            })
            .child(
                gpui_kit::component::Icon::new(if seek.muted {
                    gpui_kit::assets::IconName::VolumeX
                } else {
                    gpui_kit::assets::IconName::Volume2
                })
                .size(px(14.)),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_playback_mute(cx);
            })),
        )
        .when_some(seek.error.clone(), |this, err| {
            this.child(div().text_xs().text_color(danger_bright()).child(err))
        })
        .into_any_element()
}
