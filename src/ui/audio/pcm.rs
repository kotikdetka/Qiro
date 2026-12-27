//! A file's sound as the recognizer wants it: mono at
//! `qiro::speech::RATE`. A file still downloading is waited for.
#![deny(clippy::indexing_slicing)]

use super::{AudioError, open_decoded};
use qiro::resample::Resampler;
use rodio::Source;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// `None` when it was cancelled, cannot be read or is longer than
/// `max_secs`. Blocking: run it off the UI thread.
pub(in crate::ui) fn speech_sound(
    path: &Path,
    max_secs: f64,
    cancelled: &Arc<AtomicBool>,
) -> Option<Vec<f32>> {
    qiro::thread_guard::run_guarded(|| read(path, max_secs, cancelled).ok().flatten())?
}

fn read(
    path: &Path,
    max_secs: f64,
    cancelled: &Arc<AtomicBool>,
) -> Result<Option<Vec<f32>>, AudioError> {
    let (mut source, _) = open_decoded(path, cancelled)?;
    let channels = usize::from(source.channels().get());
    let most = (max_secs * f64::from(qiro::speech::RATE)) as usize;
    let mut resampler = Resampler::new(source.sample_rate().get(), qiro::speech::RATE);
    let mut sound = Vec::new();
    let mut mono = Vec::new();
    loop {
        mono.clear();
        while mono.len() < 4096 {
            let Some(first) = source.next() else { break };
            let rest: f32 = source.by_ref().take(channels - 1).sum();
            mono.push((first + rest) / channels as f32);
        }
        if cancelled.load(Ordering::Relaxed) || sound.len() > most {
            return Ok(None);
        }
        if mono.is_empty() {
            return Ok(Some(sound));
        }
        resampler.process(&mono, &mut sound);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::audio::engine::test_support::track_at;

    #[test]
    fn sound_comes_mono_at_the_recognizers_rate() {
        let path = track_at("speech-sound.wav", 2, 48_000);
        let sound = speech_sound(&path, 10., &Arc::default()).expect("sound");
        let seconds = sound.len() as f64 / f64::from(qiro::speech::RATE);
        assert!((seconds - 2.).abs() < 0.01, "{seconds}");
        assert_eq!(speech_sound(&path, 1., &Arc::default()), None);
        let cancelled = Arc::new(AtomicBool::new(true));
        assert_eq!(speech_sound(&path, 10., &cancelled), None);
    }
}
