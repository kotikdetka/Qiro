//! The bell of the profile's Mute button: a still icon that plays
//! mokaGram's muting or unmuting animation once when the state flips
//! (`setupNotifyButton` in `info_profile_top_bar.cpp`).
#![deny(clippy::indexing_slicing)]

use crate::ui::lottie_once::{Play, frame_canvas};
use crate::ui::motion;
use gpui_kit::component::Icon;
use gpui_kit::*;
use std::time::Instant;

const MUTING: &[u8] = include_bytes!("../../../assets/animations/profile_muting.tgs");
const UNMUTING: &[u8] = include_bytes!("../../../assets/animations/profile_unmuting.tgs");

struct BellState {
    muted: bool,
    play: Option<Play>,
}

impl BellState {
    fn stop(&mut self, window: Option<&mut Window>, cx: &mut App) {
        if let Some(play) = self.play.take() {
            cx.drop_image(play.frames, window);
        }
    }
}

#[derive(IntoElement)]
pub(super) struct MuteBell {
    chat: i64,
    muted: bool,
    size: Pixels,
    color: Hsla,
}

pub(super) fn mute_bell(chat: i64, muted: bool, size: Pixels, color: Hsla) -> MuteBell {
    MuteBell {
        chat,
        muted,
        size,
        color,
    }
}

impl RenderOnce for MuteBell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            chat,
            muted,
            size,
            color,
        } = self;
        let state = window.use_keyed_state(("mute-bell", chat as u64), cx, |_, cx| {
            cx.on_release(|bell: &mut BellState, cx| bell.stop(None, cx))
                .detach();
            BellState { muted, play: None }
        });
        let still = motion::held() || motion::interface_animations_off();
        let edge = (f32::from(size) * window.scale_factor()).round() as usize;
        let shown = state.update(cx, |bell, cx| {
            if bell.muted != muted {
                bell.muted = muted;
                bell.stop(Some(window), cx);
                let file = if muted { MUTING } else { UNMUTING };
                bell.play = (!still).then(|| Play::new(file, edge, color)).flatten();
            }
            let frame = bell.play.as_ref().and_then(|play| {
                play.frame(Instant::now())
                    .map(|index| (play.frames.clone(), index))
            });
            if frame.is_none() {
                bell.stop(Some(window), cx);
            }
            frame
        });
        let Some((frames, index)) = shown else {
            let path = if muted {
                "icons/profile-unmute.svg"
            } else {
                "icons/profile-mute.svg"
            };
            return Icon::empty()
                .path(path)
                .size(size)
                .text_color(color)
                .into_any_element();
        };
        window.request_animation_frame();
        frame_canvas(frames, index, size).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;
    use std::time::Duration;

    #[test]
    fn both_animations_decode_and_play_once() {
        for file in [MUTING, UNMUTING] {
            let play = Play::new(file, 46, gpui_kit::white()).unwrap();
            let since = Instant::now();
            assert_eq!(play.frame(since), Some(0));
            assert_eq!(play.frame(since + Duration::from_secs(2)), None);
        }
    }
}
