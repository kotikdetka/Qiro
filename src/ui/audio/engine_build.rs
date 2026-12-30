//! The pieces of building and counting a track: the frame counter that
//! reads the position off the sound, the player a build thread makes, and
//! the thread's cancel and end (`engine.rs` owns the stage that holds them).
#![deny(clippy::indexing_slicing)]

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use qiro::growing_file::ReadPlace;
use rodio::{ChannelCount, SampleRate, Source};

use super::tempo::{SharedSpeed, Tempo};
use super::{AudioError, Outlet, OutputPlayer, open_decoded};

/// Frames the mixer has taken from a track, as an absolute position.
#[derive(Debug, Default)]
pub(super) struct Probe {
    pub(super) frames: AtomicU64,
    /// Of `frames`, those the speed stretcher has read but not yet played.
    pub(super) lag: Arc<AtomicU64>,
    pub(super) rate: AtomicU32,
    /// How hard the bass hits now, 0 to 1, as `f32` bits.
    pub(super) beat: AtomicU32,
}

impl Probe {
    pub(super) fn secs(&self) -> f64 {
        let rate = self.rate.load(Ordering::Relaxed).max(1);
        let played = self
            .frames
            .load(Ordering::Relaxed)
            .saturating_sub(self.lag.load(Ordering::Relaxed));
        played as f64 / f64::from(rate)
    }
}

/// Frames are published in batches, so the audio thread does one atomic add
/// per few milliseconds of sound.
const PUBLISH_FRAMES: u64 = 256;

/// The song's low notes against how loud they have been: what a listener
/// taps along to.
struct Bass {
    /// A one-pole low-pass at 120 Hz.
    pass: f32,
    low: f32,
    /// Of the batch: the sum of squares, and its samples.
    sum: f32,
    heard: f32,
    /// The last hit dying away, and the loudness of the last second or so.
    hit: f32,
    usual: f32,
}

impl Bass {
    fn new(rate: u32, channels: u64) -> Self {
        Self {
            pass: (std::f32::consts::TAU * 120. / (rate.max(1) as f32 * channels.max(1) as f32))
                .min(1.),
            low: 0.,
            sum: 0.,
            heard: 0.,
            hit: 0.,
            usual: 0.,
        }
    }

    fn hear(&mut self, sample: f32) {
        self.low += (sample - self.low) * self.pass;
        self.sum += self.low * self.low;
        self.heard += 1.;
    }

    /// The batch is over.
    fn beat(&mut self) -> f32 {
        let loud = (self.sum / self.heard.max(1.)).sqrt();
        (self.sum, self.heard) = (0., 0.);
        // A broken decoder's sample must not stay in the filter.
        if !loud.is_finite() {
            (self.low, self.hit, self.usual) = (0., 0., 0.);
            return 0.;
        }
        self.hit = loud.max(self.hit * 0.95);
        self.usual += (loud - self.usual) * 0.006;
        if self.usual < 0.002 {
            return 0.;
        }
        ((self.hit / self.usual - 1.) / 1.5).clamp(0., 1.)
    }
}

/// Counts the frames pulled through it. Sits below the speed stretcher, so
/// the count is in track time whatever the speed, and the stretcher reports
/// how far it has read ahead ([`Probe::lag`]).
pub(super) struct Counted<S: Source> {
    inner: S,
    probe: Arc<Probe>,
    channels: u64,
    samples: u64,
    pending: u64,
    bass: Bass,
}

impl<S: Source> Counted<S> {
    /// `start_secs` is where `inner` already sits.
    fn new(inner: S, probe: Arc<Probe>, start_secs: f64) -> Self {
        let rate = inner.sample_rate().get();
        probe.rate.store(rate, Ordering::Relaxed);
        probe
            .frames
            .store((start_secs * f64::from(rate)) as u64, Ordering::Relaxed);
        let channels = u64::from(inner.channels().get());
        Self {
            inner,
            probe,
            channels,
            samples: 0,
            pending: 0,
            bass: Bass::new(rate, channels),
        }
    }

    fn publish(&mut self) {
        if self.pending > 0 {
            self.probe.frames.fetch_add(self.pending, Ordering::Relaxed);
            self.pending = 0;
            let beat = self.bass.beat();
            self.probe.beat.store(beat.to_bits(), Ordering::Relaxed);
        }
    }
}

impl<S: Source> Iterator for Counted<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = self.inner.next();
        if let Some(sample) = sample {
            self.bass.hear(sample);
            self.samples += 1;
            if self.samples >= self.channels {
                self.samples = 0;
                self.pending += 1;
                if self.pending >= PUBLISH_FRAMES {
                    self.publish();
                }
            }
        } else {
            self.publish();
        }
        sample
    }
}

impl<S: Source> Source for Counted<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

/// Samples between two looks at what a [`Gate`]'s download has ready.
const GATE_SAMPLES: u32 = 1024;

/// Plays silence while the bytes ahead of the decoder are not downloaded
/// yet, so the audio thread never waits for them. Sits above [`Counted`]:
/// the silence is not track time.
struct Gate<S: Source> {
    inner: S,
    place: Option<ReadPlace>,
    /// Samples until the next look, and what is given until then.
    left: u32,
    open: bool,
}

impl<S: Source> Gate<S> {
    fn new(inner: S, place: Option<ReadPlace>) -> Self {
        Self {
            inner,
            place,
            left: 0,
            open: true,
        }
    }
}

impl<S: Source> Iterator for Gate<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some((growing, at)) = &self.place {
            if self.left == 0 {
                self.open = growing.ahead(at.load(Ordering::Relaxed));
                // Whole frames, so the channels stay in step.
                self.left = GATE_SAMPLES * u32::from(self.inner.channels().get());
            }
            self.left -= 1;
            if !self.open {
                return Some(0.0);
            }
        }
        self.inner.next()
    }
}

impl<S: Source> Source for Gate<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

/// A freshly built player and the probe counting its frames.
pub(super) struct Built {
    pub(super) player: Arc<OutputPlayer>,
    pub(super) probe: Arc<Probe>,
    pub(super) length: Option<Duration>,
}

/// One loaded track: its player and its position probe. Dropping it stops
/// the sound.
pub(super) struct Track {
    pub(super) player: Arc<OutputPlayer>,
    pub(super) probe: Arc<Probe>,
    /// The whole file's length, as its decoder says.
    pub(super) length: Option<Duration>,
}

impl Drop for Track {
    fn drop(&mut self) {
        self.player.stop();
    }
}

/// What the sound a build brings does once it lands, and so what the old
/// sound does meanwhile: `AudioEngine::set_landing` sets both.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Landing {
    /// It plays on landing; the old sound plays on until then.
    Playing,
    /// It lands paused; the old sound is paused already.
    Held,
}

pub(super) struct Building {
    pub(super) built_for: f64,
    pub(super) latest_target: f64,
    pub(super) landing: Landing,
    pub(super) built: Receiver<Result<Built, AudioError>>,
    pub(super) _cancel: CancelOnDrop,
}

/// Tells the build thread nobody waits for it any more (a stop, a newer
/// start), so it skips the seek scan and the player.
pub(in crate::ui) struct CancelOnDrop(pub(in crate::ui) Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// The build thread's end. Dropped on a return and on a panic alike, it
/// closes the channel before it wakes the app, so the landing the wake
/// brings finds the result or the dead thread.
pub(super) struct BuildEnd {
    pub(super) done: Option<mpsc::Sender<Result<Built, AudioError>>>,
    pub(super) wake: Option<fn()>,
}

impl BuildEnd {
    pub(super) fn send(&self, result: Result<Built, AudioError>) {
        if let Some(done) = &self.done {
            let _ = done.send(result);
        }
    }
}

impl Drop for BuildEnd {
    fn drop(&mut self) {
        self.done = None;
        if let Some(wake) = self.wake {
            wake();
        }
    }
}

pub(super) fn build_paused_player(
    outlet: &Outlet,
    path: &Path,
    offset: f64,
    speed: &SharedSpeed,
    cancelled: &Arc<AtomicBool>,
) -> Result<Built, AudioError> {
    // A cancelled build's answer goes nowhere, so any error will do.
    let check = || {
        if cancelled.load(Ordering::Relaxed) {
            Err(AudioError::Open)
        } else {
            Ok(())
        }
    };
    check()?;
    let probe = Arc::new(Probe::default());
    let (mut decoded, place) = open_decoded(path, cancelled)?;
    let length = decoded.total_duration();
    check()?;
    // Seeked below `Counted`, so its `try_seek` answers only the player's
    // seeks. A source that can't seek starts from the top.
    let start = if offset > 0.05 && decoded.try_seek(Duration::from_secs_f64(offset)).is_ok() {
        offset
    } else {
        0.0
    };
    check()?;
    let counted = Counted::new(decoded, probe.clone(), start);
    let source =
        Tempo::new(Gate::new(counted, place), speed.clone()).reporting_lag(probe.lag.clone());
    let player = outlet.player();
    player.pause();
    player.append(source);
    Ok(Built {
        player: Arc::new(player),
        probe,
        length,
    })
}

#[cfg(test)]
mod tests {
    use super::Bass;
    use core::prelude::v1::test;

    /// A second of a hum, in batches of 256: the beat after each.
    fn hum(bass: &mut Bass, volume: f32) -> Vec<f32> {
        (0..44_032)
            .filter_map(|n| {
                let turn = std::f32::consts::TAU * 60. * n as f32 / 44_100.;
                bass.hear(turn.sin() * volume);
                (n % 256 == 255).then(|| bass.beat())
            })
            .collect()
    }

    #[test]
    fn a_hit_is_felt_against_what_was_before_it() {
        let mut bass = Bass::new(44_100, 1);
        assert_eq!(hum(&mut bass, 0.).last(), Some(&0.));
        for _ in 0..5 {
            hum(&mut bass, 0.1);
        }
        let even = hum(&mut bass, 0.1).last().copied().unwrap_or(1.);
        let hit = hum(&mut bass, 0.6).into_iter().fold(0., f32::max);
        assert!(even < 0.4 && hit > 0.9, "{even} {hit}");
        bass.hear(f32::NAN);
        assert_eq!(bass.beat(), 0.);
        assert!(hum(&mut bass, 0.1).iter().all(|beat| beat.is_finite()));
    }
}
