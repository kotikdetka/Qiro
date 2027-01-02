//! A file's sound as the recognizer wants it: mono at
//! `qiro::speech::RATE`. A file still downloading is waited for.
#![deny(clippy::indexing_slicing)]

use super::{AudioError, open_decoded};
use qiro::resample::Resampler;
use qiro::video_decode::Soundtrack;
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
    let most = (max_secs * f64::from(qiro::speech::RATE)) as usize;
    // rodio hands the picture track of a video to the sound decoder.
    let is_video = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"));
    if let Some(track) = is_video
        .then(|| Soundtrack::open(path, cancelled))
        .flatten()
    {
        return Ok(read_video(track, most, cancelled));
    }
    let (mut source, _) = open_decoded(path, cancelled)?;
    let channels = usize::from(source.channels().get());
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

fn read_video(track: Soundtrack, most: usize, cancelled: &AtomicBool) -> Option<Vec<f32>> {
    let channels = usize::from(track.channels);
    let mut resampler = Resampler::new(track.sample_rate, qiro::speech::RATE);
    let mut sound = Vec::new();
    for chunk in track {
        if cancelled.load(Ordering::Relaxed) || sound.len() > most {
            return None;
        }
        let mono: Vec<f32> = chunk
            .samples
            .chunks(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect();
        resampler.process(&mono, &mut sound);
    }
    // A cancelled download ends the track early.
    (!cancelled.load(Ordering::Relaxed) && sound.len() <= most).then_some(sound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::audio::engine::test_support::track_at;

    #[test]
    fn a_video_gives_its_sound_and_not_its_pictures() {
        if let Some(reason) = qiro::video_decode::unavailable_reason() {
            eprintln!("no video decoder: {reason}");
            return;
        }
        let clip = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/clip-h264-aac.mp4");
        let sound = speech_sound(&clip, 10., &Arc::default()).expect("sound");
        let seconds = sound.len() as f64 / f64::from(qiro::speech::RATE);
        assert!(seconds > 0.9, "{seconds}");
        assert!(sound.iter().any(|sample| sample.abs() > 0.01));
    }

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
