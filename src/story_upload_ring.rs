//! The ring of a poster whose story is on its way, in the stories strip
//! (tdesktop `Dialogs::Stories::List::updateUploadAnimation`,
//! `dialogs/ui/dialogs_stories_list.cpp`): an accent arc that turns once
//! every three seconds and grows with the upload, a red ring once the post
//! failed, and, once the story is live, the arc folding into the first
//! segment of the poster's ring.
//!
//! Pure: the UI feeds it the post's state and the time in milliseconds,
//! and paints the [`RingFrame`] it returns.
#![deny(clippy::indexing_slicing)]

use crate::story_ring::{RingArc, StoryRing, arcs};

/// `kUploadRotationDuration`: one turn.
pub const ROTATION_MS: f32 = 3000.0;
/// `kUploadProgressDuration`: the arc eases to new progress.
const PROGRESS_MS: f32 = 300.0;
/// `kUploadArcMin`, degrees.
const ARC_MIN: f32 = 4.0;
/// `kFinishMorphDuration`.
pub const FINISH_MS: f32 = 500.0;
/// `kFailFadeDuration`.
const FAIL_FADE_MS: f32 = 350.0;

/// What the post is doing now, as the strip sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UploadShown {
    /// On its way; `progress` is 0 to 1.
    Growing {
        progress: f32,
    },
    /// Live: the poster's ring now has `ring`.
    Posted {
        ring: Option<StoryRing>,
    },
    Failed,
}

/// Where the ring's motion is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Motion {
    /// The arc eases from `from` to `to` (0 to 1) since `since`.
    Growing { from: f32, to: f32, since: f32 },
    /// The arc last shown (counter-clockwise `start`, `sweep`) folds into
    /// `target` since `since`; `None` fades it out (no segment to join).
    Finishing {
        start: f32,
        sweep: f32,
        target: Option<RingArc>,
        since: f32,
    },
    /// The red ring fades in since `since`.
    Failed { since: f32 },
}

/// One poster's upload ring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UploadRing {
    /// When the turning began: the angle is measured from here.
    origin: f32,
    motion: Motion,
}

/// What to paint: an arc counter-clockwise from `start` (degrees from 3
/// o'clock, like [`RingArc`]) over `sweep`, at `opacity`, in `ink`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingFrame {
    pub start: f32,
    pub sweep: f32,
    pub opacity: f32,
    pub ink: RingInk,
}

/// The colour of the ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingInk {
    /// The accent arc of a post on its way or folding in.
    Accent,
    /// The whole ring of a failed post, in the attention colour.
    Attention,
}

/// `Decelerate`.
fn decelerate(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}

/// `anim::sineInOut`.
fn sine_in_out(t: f32) -> f32 {
    -((std::f32::consts::PI * t).cos() - 1.0) / 2.0
}

/// `EaseOutQuint`.
fn ease_out_quint(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(5)
}

fn progress_of(since: f32, now: f32, duration: f32) -> f32 {
    ((now - since) / duration).clamp(0.0, 1.0)
}

/// The angle from `from` to `to` the short way, in (-180, 180].
fn turn(from: f32, to: f32) -> f32 {
    let mut delta = (to - from).rem_euclid(360.0);
    if delta > 180.0 {
        delta -= 360.0;
    }
    delta
}

impl UploadRing {
    /// A post the strip first sees at `now`.
    pub fn new(shown: UploadShown, now: f32) -> Self {
        let motion = match shown {
            UploadShown::Growing { progress } => Motion::Growing {
                from: progress,
                to: progress,
                since: now,
            },
            // Seen only once it was live: nothing is left to show.
            UploadShown::Posted { .. } => Motion::Finishing {
                start: 0.0,
                sweep: 0.0,
                target: None,
                since: now - FINISH_MS,
            },
            UploadShown::Failed => Motion::Failed {
                since: now - FAIL_FADE_MS,
            },
        };
        Self {
            origin: now,
            motion,
        }
    }

    /// The post's state at `now`.
    pub fn follow(&mut self, shown: UploadShown, now: f32) {
        self.motion = match (self.motion, shown) {
            (Motion::Growing { to, .. }, UploadShown::Growing { progress }) if to == progress => {
                return;
            }
            (_, UploadShown::Growing { progress }) => Motion::Growing {
                from: self.shown_progress(now).min(progress),
                to: progress,
                since: now,
            },
            (Motion::Finishing { .. }, UploadShown::Posted { .. })
            | (Motion::Failed { .. }, UploadShown::Failed) => return,
            (_, UploadShown::Posted { ring }) => {
                let arc = self.frame(now);
                Motion::Finishing {
                    start: arc.start,
                    sweep: arc.sweep,
                    target: ring.and_then(|ring| arcs(ring).into_iter().next()),
                    since: now,
                }
            }
            (_, UploadShown::Failed) => Motion::Failed { since: now },
        };
    }

    fn shown_progress(&self, now: f32) -> f32 {
        match self.motion {
            Motion::Growing { from, to, since } => {
                from + (to - from) * decelerate(progress_of(since, now, PROGRESS_MS))
            }
            _ => 0.0,
        }
    }

    /// What to paint at `now`.
    pub fn frame(&self, now: f32) -> RingFrame {
        match self.motion {
            Motion::Growing { .. } => {
                let spin = (now - self.origin).rem_euclid(ROTATION_MS) / ROTATION_MS;
                let sweep = (360.0 * self.shown_progress(now)).max(ARC_MIN);
                // tdesktop draws clockwise from `90 - spin * 360`; the same
                // arc counter-clockwise starts `sweep` before.
                RingFrame {
                    start: 90.0 - spin * 360.0 - sweep,
                    sweep,
                    opacity: 1.0,
                    ink: RingInk::Accent,
                }
            }
            Motion::Finishing {
                start,
                sweep,
                target,
                since,
            } => {
                let t = sine_in_out(progress_of(since, now, FINISH_MS));
                match target {
                    Some(target) => RingFrame {
                        start: start + turn(start, target.start) * t,
                        sweep: sweep + (target.sweep - sweep) * t,
                        opacity: 1.0,
                        ink: RingInk::Accent,
                    },
                    None => RingFrame {
                        start,
                        sweep,
                        opacity: 1.0 - t,
                        ink: RingInk::Accent,
                    },
                }
            }
            Motion::Failed { since } => RingFrame {
                start: 0.0,
                sweep: 360.0,
                opacity: ease_out_quint(progress_of(since, now, FAIL_FADE_MS)),
                ink: RingInk::Attention,
            },
        }
    }

    /// The fold into the poster's ring is over: the ring is drawn as usual.
    pub fn finished(&self, now: f32) -> bool {
        matches!(self.motion, Motion::Finishing { since, .. } if now - since >= FINISH_MS)
    }

    /// The ring changes over time (it needs frames): anything but a red
    /// ring that faded in.
    pub fn moving(&self, now: f32) -> bool {
        match self.motion {
            Motion::Growing { .. } => true,
            Motion::Finishing { .. } => !self.finished(now),
            Motion::Failed { since } => now - since < FAIL_FADE_MS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn the_arc_turns_and_grows_with_the_upload() {
        let mut ring = UploadRing::new(UploadShown::Growing { progress: 0.0 }, 0.0);
        let first = ring.frame(0.0);
        assert!(close(first.sweep, ARC_MIN), "never shorter than 4 degrees");
        assert!(
            close(first.start + first.sweep, 90.0),
            "it starts at the top"
        );
        // A quarter turn later the head moved a quarter, clockwise.
        let later = ring.frame(ROTATION_MS / 4.0);
        assert!(close(later.start + later.sweep, 0.0));

        ring.follow(UploadShown::Growing { progress: 0.5 }, 1000.0);
        assert!(ring.frame(1000.0).sweep < 10.0, "it eases, not jumps");
        assert!(close(ring.frame(1000.0 + PROGRESS_MS).sweep, 180.0));
        assert!(ring.moving(5000.0));
    }

    #[test]
    fn a_posted_story_folds_into_its_first_segment() {
        let mut ring = UploadRing::new(UploadShown::Growing { progress: 1.0 }, 0.0);
        let shown = StoryRing {
            count: 3,
            unread: 1,
        };
        ring.follow(UploadShown::Posted { ring: Some(shown) }, 100.0);
        assert!(!ring.finished(100.0 + FINISH_MS - 1.0));
        let end = ring.frame(100.0 + FINISH_MS);
        let target = arcs(shown).into_iter().next().unwrap();
        assert!(close(end.sweep, target.sweep));
        assert!(close(turn(end.start, target.start), 0.0));
        assert!(ring.finished(100.0 + FINISH_MS));
        assert!(!ring.moving(100.0 + FINISH_MS));
        // Telling it again changes nothing.
        ring.follow(UploadShown::Posted { ring: Some(shown) }, 900.0);
        assert!(ring.finished(900.0));
    }

    #[test]
    fn a_failed_post_fades_in_red_and_a_retry_turns_again() {
        let mut ring = UploadRing::new(UploadShown::Growing { progress: 0.2 }, 0.0);
        ring.follow(UploadShown::Failed, 50.0);
        let fading = ring.frame(50.0);
        assert!(fading.ink == RingInk::Attention && fading.opacity < 0.01);
        assert!(close(ring.frame(50.0 + FAIL_FADE_MS).opacity, 1.0));
        assert!(!ring.moving(50.0 + FAIL_FADE_MS));
        ring.follow(UploadShown::Growing { progress: 0.0 }, 1000.0);
        assert_eq!(ring.frame(1000.0).ink, RingInk::Accent);
    }

    #[test]
    fn a_story_with_no_ring_left_fades_out() {
        let mut ring = UploadRing::new(UploadShown::Growing { progress: 1.0 }, 0.0);
        ring.follow(UploadShown::Posted { ring: None }, 0.0);
        assert!(close(ring.frame(FINISH_MS).opacity, 0.0));
        let seen_late = UploadRing::new(UploadShown::Posted { ring: None }, 10.0);
        assert!(seen_late.finished(10.0));
    }
}
