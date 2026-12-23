//! An animation built into the app, played once in one colour and held on
//! its last frame (mokaGram `Lottie::MakeIcon` with a `color`).
#![deny(clippy::indexing_slicing)]

use crate::ui::motion;
use gpui_kit::*;
use qiro::sticker_playback::decode_tgs_bytes;
use std::sync::Arc;
use std::time::Instant;

/// Frames kept for one play; a longer clip is sampled down to this.
const MAX_FRAMES: usize = 90;

/// One play of an animation, its frames in one colour.
pub(in crate::ui) struct Play {
    since: Instant,
    fps: f64,
    pub(in crate::ui) frames: Arc<RenderImage>,
}

impl Play {
    pub(in crate::ui) fn new(file: &[u8], edge: usize, color: Hsla) -> Option<Self> {
        let clip = decode_tgs_bytes(file, edge, MAX_FRAMES, 60.).ok()?;
        let tint = Rgba::from(color);
        let [b, g, r] = [tint.b, tint.g, tint.r].map(|part| (part * 255.).round() as u8);
        let side = u32::try_from(edge).ok()?;
        let frames = clip.frames.into_iter().filter_map(|mut pixels| {
            for pixel in pixels.as_chunks_mut::<4>().0 {
                let [pb, pg, pr, _] = pixel;
                (*pb, *pg, *pr) = (b, g, r);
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
    pub(in crate::ui) fn frame(&self, now: Instant) -> Option<usize> {
        let at = now.saturating_duration_since(self.since).as_secs_f64() * self.fps;
        (at < self.frames.frame_count() as f64).then_some(at as usize)
    }

    fn last(&self) -> usize {
        self.frames.frame_count().saturating_sub(1)
    }
}

/// `frame` of `frames` as a square of `size`.
pub(in crate::ui) fn frame_canvas(
    frames: Arc<RenderImage>,
    frame: usize,
    size: Pixels,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let _ = window.paint_image(bounds, bounds, Corners::default(), frames, frame, false);
        },
    )
    .size(size)
}

struct Held(Option<Play>);

/// `file` played once from the first time `id` is drawn.
#[derive(IntoElement)]
pub(in crate::ui) struct LottieOnce {
    pub id: &'static str,
    pub file: &'static [u8],
    pub size: Pixels,
    pub color: Hsla,
}

impl RenderOnce for LottieOnce {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let edge = (f32::from(self.size) * window.scale_factor()).round() as usize;
        let (file, color) = (self.file, self.color);
        let held = window.use_keyed_state(self.id, cx, |_, cx| {
            cx.on_release(|held: &mut Held, cx| {
                if let Some(play) = held.0.take() {
                    cx.drop_image(play.frames, None);
                }
            })
            .detach();
            Held(Play::new(file, edge, color))
        });
        let still = motion::held() || motion::interface_animations_off();
        let shown = held.read(cx).0.as_ref().map(|play| {
            let due = (!still).then(|| play.frame(Instant::now())).flatten();
            (play.frames.clone(), due, play.last())
        });
        let Some((frames, due, last)) = shown else {
            return div().size(self.size).into_any_element();
        };
        if due.is_some() {
            window.request_animation_frame();
        }
        frame_canvas(frames, due.unwrap_or(last), self.size).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Play;
    use std::time::Duration;

    #[test]
    fn the_collectible_animations_decode_and_end() {
        for file in [
            include_bytes!("../../assets/animations/collectible_username.tgs").as_slice(),
            include_bytes!("../../assets/animations/collectible_phone.tgs").as_slice(),
        ] {
            let play = Play::new(file, 64, gpui_kit::white()).unwrap();
            assert_eq!(play.frame(play.since), Some(0));
            assert_eq!(play.frame(play.since + Duration::from_secs(4)), None);
        }
    }
}
