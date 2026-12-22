//! The bell of the profile's Mute button: a still icon that plays
//! mokaGram's muting or unmuting animation once when the state flips
//! (`setupNotifyButton` in `info_profile_top_bar.cpp`).
#![deny(clippy::indexing_slicing)]

use crate::ui::motion;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::*;
use qiro::sticker_playback::decode_tgs_bytes;
use std::sync::Arc;
use std::time::Instant;

const MUTING: &[u8] = include_bytes!("../../../assets/animations/profile_muting.tgs");
const UNMUTING: &[u8] = include_bytes!("../../../assets/animations/profile_unmuting.tgs");

/// One play of an animation, its frames in the text colour.
struct Play {
    since: Instant,
    fps: f64,
    frames: Arc<RenderImage>,
}

impl Play {
    fn new(muted: bool, edge: usize, color: Hsla) -> Option<Self> {
        let file = if muted { MUTING } else { UNMUTING };
        let clip = decode_tgs_bytes(file, edge, 60, 60.).ok()?;
        let tint = Rgba::from(color);
        let [b, g, r] = [tint.b, tint.g, tint.r].map(|part| (part * 255.).round() as u8);
        let side = u32::try_from(edge).ok()?;
        let frames = clip.frames.into_iter().filter_map(|mut pixels| {
            for pixel in pixels.chunks_exact_mut(4) {
                if let [pb, pg, pr, _] = pixel {
                    (*pb, *pg, *pr) = (b, g, r);
                }
            }
            image::RgbaImage::from_raw(side, side, pixels).map(image::Frame::new)
        });
        Some(Self {
            since: Instant::now(),
            fps: clip.fps,
            frames: Arc::new(RenderImage::new(
                frames.collect::<smallvec::SmallVec<[_; 1]>>(),
            )),
        })
    }

    /// The frame due at `now`, `None` once the play is over.
    fn frame(&self, now: Instant) -> Option<usize> {
        let at = now.saturating_duration_since(self.since).as_secs_f64() * self.fps;
        (at < self.frames.frame_count() as f64).then_some(at as usize)
    }
}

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
}

pub(super) fn mute_bell(chat: i64, muted: bool, size: Pixels) -> MuteBell {
    MuteBell { chat, muted, size }
}

impl RenderOnce for MuteBell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { chat, muted, size } = self;
        let color = cx.theme().foreground;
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
                bell.play = (!still).then(|| Play::new(muted, edge, color)).flatten();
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
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let _ =
                    window.paint_image(bounds, bounds, Corners::default(), frames, index, false);
            },
        )
        .size(size)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Play;
    use std::time::Duration;

    #[test]
    fn both_animations_decode_and_play_once() {
        for muted in [true, false] {
            let play = Play::new(muted, 46, gpui_kit::white()).unwrap();
            assert_eq!(play.frame(play.since), Some(0));
            assert_eq!(play.frame(play.since + Duration::from_secs(2)), None);
        }
    }
}
