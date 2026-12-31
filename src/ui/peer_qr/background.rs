//! What the background is made of beyond plain emoji: the playing premium
//! emoji, and the looks kept on this computer for profile screenshots
//! ([`qiro::peer_qr::looks`]).
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::{QrFace, art};
use gpui_kit::*;
use qiro::ids::FileId;
use qiro::peer_qr::state::{QrAction, QrPeer};
use qiro::peer_qr::theme::{ThemeChoice, ThemeEmoji, ThemeGift};
use qiro::telegram::envelope::StickerFormat;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// The side the frames are drawn at: sharp in the box on a 2x screen and
/// good for the exported picture.
const EDGE: usize = 144;
const EDGE_PIXELS: u32 = 144;
const MAX_FPS: f64 = 30.;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ArtKey {
    /// A custom emoji, by id.
    Emoji(i64),
    /// A gift's model, by file.
    Model(FileId),
}

/// The picked premium emoji and the gift's model, every frame of each in
/// one image.
#[derive(Default)]
pub(in crate::ui) struct CustomArt {
    playing: HashMap<ArtKey, art::Slot>,
}

impl CustomArt {
    pub(super) fn clear(&mut self) {
        let images = self
            .playing
            .drain()
            .filter_map(|(_, slot)| slot.ready().map(|(image, _)| image))
            .collect::<Vec<_>>();
        super::super::image_budget::retire_all(images);
    }
}

/// The frame of `image` shown `elapsed_ms` into the animation.
pub(super) fn frame_at(image: &RenderImage, elapsed_ms: i64) -> usize {
    let (numer, denom) = image.delay(0).numer_denom_ms();
    let frame_ms = f64::from(numer.max(1)) / f64::from(denom.max(1));
    (elapsed_ms.max(0) as f64 / frame_ms) as usize % image.frame_count().max(1)
}

/// Every frame of the emoji in `path` as BGRA; one made to take a color is
/// white, as on the dark backdrop.
fn decode(path: &Path, format: StickerFormat, repaint: bool) -> Option<Arc<RenderImage>> {
    let cancelled = AtomicBool::new(false);
    let max = qiro::sticker_playback::MAX_STICKER_FRAMES;
    let (side, frames, fps) = match format {
        StickerFormat::Tgs => {
            let decoded = qiro::sticker_playback::decode_tgs_sized(
                path,
                EDGE,
                max,
                MAX_FPS,
                qiro::sticker_playback::FitzType::None,
                &cancelled,
            )
            .ok()?;
            ((EDGE_PIXELS, EDGE_PIXELS), decoded.frames, decoded.fps)
        }
        StickerFormat::Webm => {
            let dir = qiro::scratch::temp_work_dir("qiro-background-emoji");
            let child = Arc::new(qiro::video::Extraction::default());
            let decoded = qiro::sticker_playback::decode_webm_sized(
                path, &dir, EDGE, max, &child, &cancelled,
            )
            .ok()?;
            ((decoded.width, decoded.height), decoded.frames, decoded.fps)
        }
        // A static emoji, or a file that may still be one.
        StickerFormat::Webp | StickerFormat::Unknown => {
            let image = image::open(path)
                .ok()?
                .resize(
                    EDGE_PIXELS,
                    EDGE_PIXELS,
                    image::imageops::FilterType::Triangle,
                )
                .into_rgba8();
            let size = image.dimensions();
            let mut pixels = image.into_raw();
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            (size, vec![pixels], 1.)
        }
    };
    let delay = image::Delay::from_saturating_duration(Duration::from_secs_f64(1. / fps.max(1.)));
    let frames = frames
        .into_iter()
        .filter_map(|bytes| {
            let mut image = image::RgbaImage::from_raw(side.0, side.1, bytes)?;
            if repaint {
                for pixel in image.as_chunks_mut::<4>().0 {
                    let [_, _, _, alpha] = *pixel;
                    *pixel = [255, 255, 255, alpha];
                }
            }
            Some(image::Frame::from_parts(image, 0, 0, delay))
        })
        .collect::<Vec<_>>();
    (!frames.is_empty()).then(|| Arc::new(RenderImage::new(frames)))
}

impl QiroApp {
    /// The picture of one pick and, for a premium one, when it was ready.
    pub(super) fn qr_pick_image(
        &self,
        pick: &ThemeEmoji,
    ) -> Option<(Arc<RenderImage>, Option<Instant>)> {
        match pick {
            ThemeEmoji::Plain(emoji) => self.qr_emoji_still(emoji).map(|image| (image, None)),
            ThemeEmoji::Custom(id) => {
                let (image, at) = self
                    .peer_qr
                    .custom
                    .playing
                    .get(&ArtKey::Emoji(*id))?
                    .ready()?;
                Some((image, Some(at)))
            }
        }
    }

    /// Whether every pick can be drawn, `None` when one never will.
    pub(super) fn qr_picks_ready(&self) -> Option<bool> {
        let open = self.peer_qr.open.as_ref()?;
        let failed = open.state.emoji().iter().any(|pick| match pick {
            ThemeEmoji::Plain(_) => false,
            ThemeEmoji::Custom(id) => {
                matches!(
                    self.peer_qr.custom.playing.get(&ArtKey::Emoji(*id)),
                    Some(art::Slot::Failed)
                )
            }
        });
        (!failed).then(|| {
            open.state
                .emoji()
                .iter()
                .all(|pick| self.qr_pick_image(pick).is_some())
        })
    }

    /// `gift`'s playing model.
    pub(super) fn qr_playing_model(&self, gift: &ThemeGift) -> Option<Arc<RenderImage>> {
        let key = ArtKey::Model(gift.model.as_ref()?.file_id);
        let (image, _) = self.peer_qr.custom.playing.get(&key)?.ready()?;
        Some(image)
    }

    /// Look up, download and decode the premium emoji or the gift's model
    /// of the background.
    pub(super) fn qr_prepare_custom_art(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.peer_qr.open.as_ref() else {
            return;
        };
        let model = open.state.gift().and_then(|gift| gift.model.clone());
        let ids: Vec<i64> = open
            .state
            .emoji()
            .iter()
            .filter_map(|pick| match pick {
                ThemeEmoji::Custom(id) => Some(*id),
                ThemeEmoji::Plain(_) => None,
            })
            .filter(|id| {
                !self
                    .peer_qr
                    .custom
                    .playing
                    .contains_key(&ArtKey::Emoji(*id))
            })
            .collect();
        if !ids.is_empty()
            && let Some(live) = self.live.as_mut()
        {
            live.driver.resolve_theme_emoji(ids.clone());
        }
        let mut missing: Vec<FileId> = Vec::new();
        let emoji = ids.into_iter().filter_map(|id| {
            let item = self
                .session()?
                .stickers
                .emoji
                .custom_emoji_stickers
                .lookup(id)?;
            Some((
                ArtKey::Emoji(id),
                item.file_id,
                item.format,
                item.needs_repainting,
            ))
        });
        let model = model
            .map(|model| {
                (
                    ArtKey::Model(model.file_id),
                    model.file_id,
                    model.format,
                    false,
                )
            })
            .filter(|(key, ..)| !self.peer_qr.custom.playing.contains_key(key));
        for (id, file, format, repaint) in emoji.chain(model).collect::<Vec<_>>() {
            let Some(path) = self.qr_art_file(file, &mut missing) else {
                continue;
            };
            let job = self.run_off_ui_held(
                move || decode(&path, format, repaint),
                move |this, image, cx| {
                    if let Some(slot) = this.peer_qr.custom.playing.get_mut(&id) {
                        *slot = match image {
                            Some(image) => art::Slot::Ready {
                                image,
                                at: Instant::now(),
                            },
                            None => art::Slot::Failed,
                        };
                    }
                    cx.notify();
                },
                cx,
            );
            self.peer_qr
                .custom
                .playing
                .insert(id, art::Slot::Loading { _job: job });
        }
        if !missing.is_empty()
            && let Some(live) = self.live.as_mut()
        {
            live.driver.download_share_theme_files(&missing);
        }
    }

    fn qr_art_file(&self, file: FileId, missing: &mut Vec<FileId>) -> Option<PathBuf> {
        let path = self
            .session()?
            .media
            .files
            .get(&file.0)
            .and_then(|known| known.usable_path())
            .map(PathBuf::from);
        if path.is_none() && file.0 != 0 {
            missing.push(file);
        }
        path
    }

    /// The box shows a profile screenshot, whose background is yours alone.
    pub(in crate::ui) fn qr_is_profile(&self) -> bool {
        self.peer_qr
            .open
            .as_ref()
            .is_some_and(|open| open.face == QrFace::Profile)
    }

    /// Show the background kept for `peer`; `false` when there is none.
    pub(super) fn qr_serve_look(&mut self, peer: QrPeer, cx: &mut Context<Self>) -> bool {
        if !self.qr_is_profile() {
            return false;
        }
        let account = self.session().and_then(|session| session.my_user_id);
        let look = account
            .zip(self.qr_data_mut())
            .and_then(|(account, data)| data.looks.get(account, peer));
        let Some(look) = look else {
            return false;
        };
        self.qr_act(QrAction::Served(look), cx);
        true
    }

    /// Ask for the stickers of a kept gift background.
    pub(super) fn qr_fetch_look_gift(&mut self) {
        let slug = self
            .peer_qr
            .open
            .as_ref()
            .filter(|open| open.face == QrFace::Profile)
            .and_then(|open| open.state.gift())
            .filter(|gift| gift.model.is_none())
            .map(|gift| gift.slug.clone());
        if let (Some(slug), Some(live)) = (slug, self.live.as_mut()) {
            let _ = live.driver.fetch_look_gift(&slug);
        }
    }

    /// Keep a profile screenshot's background on this computer.
    pub(super) fn qr_keep_look(&mut self, choice: ThemeChoice) {
        let account = self.session().and_then(|session| session.my_user_id);
        if let (Some(account), Some(peer), Some(data)) =
            (account, self.qr_peer(), self.qr_data_mut())
        {
            data.looks.keep(account, peer, choice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RenderImage, frame_at};

    #[test]
    fn a_premium_emoji_plays_by_its_own_clock_and_loops() {
        let delay = image::Delay::from_numer_denom_ms(40, 1);
        let frames = (0..5)
            .map(|_| image::Frame::from_parts(image::RgbaImage::new(1, 1), 0, 0, delay))
            .collect::<Vec<_>>();
        let image = RenderImage::new(frames);
        let shown = [0, 39, 40, 199, 200, 1_040].map(|ms| frame_at(&image, ms));
        assert_eq!(shown, [0, 0, 1, 4, 0, 1]);
    }
}
