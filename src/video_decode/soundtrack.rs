//! The sound of a video file on its own: a round video is heard by the
//! recognizer without being played.

use super::{AudioChunk, Demuxer, Item, OpenOptions, ffi};
use crate::growing_file::{self, Source};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Soundtrack {
    demuxer: ffi::FfiDemuxer,
    pub sample_rate: u32,
    pub channels: u16,
}

impl Soundtrack {
    /// `None` when the file has no sound or cannot be read. Blocking.
    pub fn open(path: &Path, cancelled: &Arc<AtomicBool>) -> Option<Self> {
        // The pictures between the sounds are decoded too: keep them tiny.
        let options = OpenOptions {
            want_audio: true,
            ..OpenOptions::inline(16)
        };
        let demuxer = match growing_file::source(path) {
            Source::Whole(path) => ffi::FfiDemuxer::open(&path, &options),
            Source::Growing(file) => {
                let cancelled = cancelled.clone();
                let given_up = Box::new(move || cancelled.load(Ordering::Relaxed));
                ffi::FfiDemuxer::open_growing(&file, &options, given_up)
            }
        }
        .ok()?;
        let info = demuxer.info();
        (info.has_audio && info.sample_rate > 0 && info.channels > 0).then_some(Self {
            demuxer,
            sample_rate: info.sample_rate,
            channels: info.channels,
        })
    }
}

impl Iterator for Soundtrack {
    type Item = AudioChunk;

    fn next(&mut self) -> Option<AudioChunk> {
        loop {
            if let Some(sound) = self.demuxer.next_sound().ok()? {
                return Some(sound);
            }
            // Out of reach behind too many pictures: get past one.
            if let Item::Audio(sound) = self.demuxer.next().ok()?? {
                return Some(sound);
            }
        }
    }
}
