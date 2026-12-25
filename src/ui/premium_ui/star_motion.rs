//! How the cover star moves and what flies around it, carried over from
//! Telegram Desktop through mokaGram (GPL-3.0-or-later, see
//! THIRD_PARTY.md): the gestures of `premium_star.cpp` (the entering
//! turn, the idle bag, the drag and the spring back) and the sparkles of
//! `premium_star_particles.cpp`. Time is in milliseconds from the cover's
//! first frame.
#![deny(clippy::indexing_slicing)]

use super::star_model::Pose;

/// `kShimmerSpeed` (per second), `kDragYaw`, `kDragPitch`, `kMaxPitch`.
const SHIMMER_SPEED: f64 = 0.03;
const DRAG_YAW: f32 = 0.5;
const DRAG_PITCH: f32 = 0.3;
const MAX_PITCH: f32 = 50.;
/// `kMaxFrameDelta`, `kEnterDelay`, `kEnterYaw`, `kBackDuration`, `kIdleDelay`.
const MAX_FRAME_DELTA: f64 = 66.;
const ENTER_DELAY: f64 = 200.;
const ENTER_YAW: f32 = -360.;
const BACK_DURATION: f64 = 600.;
const IDLE_DELAY: f64 = 2000.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Easing {
    Linear,
    Default,
    EaseOut,
    EaseOutQuint,
    Overshoot,
}

/// `CubicBezier` from `premium_3d_support.cpp`: y at the x = `t`.
fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, t: f64) -> f64 {
    let curve = |a: f64, b: f64, s: f64| {
        let r = 1. - s;
        3. * r * r * s * a + 3. * r * s * s * b + s * s * s
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..30 {
        let mid = (lo + hi) / 2.;
        if curve(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve(y1, y2, (lo + hi) / 2.)
}

fn ease(easing: Easing, t: f64) -> f64 {
    match easing {
        Easing::Linear => t,
        Easing::Default => cubic_bezier(0.25, 0.1, 0.25, 1., t),
        Easing::EaseOut => cubic_bezier(0., 0., 0.58, 1., t),
        Easing::EaseOutQuint => cubic_bezier(0.23, 1., 0.32, 1., t),
        Easing::Overshoot => overshoot(t),
    }
}

/// `Overshoot` with tension 2.
fn overshoot(t: f64) -> f64 {
    let u = t - 1.;
    u * u * (3. * u + 2.) + 1.
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Channel {
    Yaw,
    Pitch,
    Bob,
}

#[derive(Clone, Debug)]
struct Track {
    channel: Channel,
    values: Vec<f32>,
    delay: f64,
    duration: f64,
    easing: Easing,
}

fn track(channel: Channel, values: &[f32], delay: f64, duration: f64, easing: Easing) -> Track {
    Track {
        channel,
        values: values.to_vec(),
        delay,
        duration,
        easing,
    }
}

impl Track {
    fn value(&self, eased: f64) -> f32 {
        let last = self.values.len().saturating_sub(1);
        let at = |i: usize| self.values.get(i).copied().unwrap_or(0.);
        if last == 0 {
            return at(0);
        }
        let position = eased * last as f64;
        let segment = (position.floor().max(0.) as usize).min(last - 1);
        let local = (position - segment as f64) as f32;
        at(segment) + local * (at(segment + 1) - at(segment))
    }
}

#[derive(Clone, Debug)]
struct Gesture {
    tracks: Vec<Track>,
    start: f64,
    total: f64,
}

/// Where the star is in its life.
#[derive(Clone, Debug)]
enum Stage {
    /// Just shown: the entering turn starts at `at`.
    Entering { at: f64 },
    /// A gesture plays.
    Playing(Gesture),
    /// At rest until `until`, then the next idle gesture.
    Resting { until: f64 },
    /// The pointer holds the star.
    Dragging { last: (f32, f32) },
}

/// A tiny xorshift: `base::RandomIndex` without a global.
#[derive(Clone, Debug)]
pub(super) struct Random(u64);

impl Random {
    pub(super) fn seeded(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// 0 to 1.
    pub(super) fn unit(&mut self) -> f32 {
        self.index(10_000) as f32 / 9_999.
    }

    pub(super) fn index(&mut self, count: usize) -> usize {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        if count == 0 {
            0
        } else {
            (x % count as u64) as usize
        }
    }
}

/// The star's motion.
#[derive(Clone, Debug)]
pub(super) struct Motion {
    stage: Stage,
    pose: Pose,
    shimmer: f64,
    last_frame: f64,
    bag: Vec<usize>,
    random: Random,
}

impl Motion {
    /// A star shown at `now`.
    pub(super) fn new(now: f64, seed: u64) -> Self {
        Self {
            stage: Stage::Entering {
                at: now + ENTER_DELAY,
            },
            pose: Pose::default(),
            shimmer: 0.,
            last_frame: now,
            bag: Vec::new(),
            random: Random(seed | 1),
        }
    }

    pub(super) fn pose(&self) -> Pose {
        Pose {
            shimmer: self.shimmer as f32,
            ..self.pose
        }
    }

    /// One frame at `now`. Returns a fling strength when the star sprang
    /// back from the entering turn.
    pub(super) fn frame(&mut self, now: f64) -> Option<f32> {
        let delta = (now - self.last_frame).clamp(1., MAX_FRAME_DELTA);
        self.last_frame = now;
        self.shimmer = (self.shimmer + delta / 1000. * SHIMMER_SPEED).fract();
        match &self.stage {
            Stage::Entering { at } if now >= *at => {
                // A whole turn back to the shown pose, so nothing jumps.
                self.pose.yaw += ENTER_YAW;
                return self.spring_back(now);
            }
            Stage::Entering { .. } | Stage::Dragging { .. } => {}
            Stage::Resting { until } => {
                if now >= *until {
                    self.idle_gesture(now);
                }
            }
            Stage::Playing(gesture) => {
                let elapsed = now - gesture.start;
                let mut pose = self.pose;
                for track in &gesture.tracks {
                    if elapsed < track.delay {
                        continue;
                    }
                    let local = (elapsed - track.delay).min(track.duration);
                    let fraction = if track.duration > 0. {
                        local / track.duration
                    } else {
                        1.
                    };
                    let value = track.value(ease(track.easing, fraction));
                    match track.channel {
                        Channel::Yaw => pose.yaw = value,
                        Channel::Pitch => pose.pitch = value,
                        Channel::Bob => pose.bob = value,
                    }
                }
                self.pose = pose;
                if elapsed >= gesture.total {
                    self.pose.yaw = 0.;
                    self.stage = Stage::Resting {
                        until: now + IDLE_DELAY,
                    };
                }
            }
        }
        None
    }

    pub(super) fn press(&mut self, at: (f32, f32)) {
        self.stage = Stage::Dragging { last: at };
    }

    pub(super) fn drag(&mut self, at: (f32, f32)) {
        if let Stage::Dragging { last } = &mut self.stage {
            let (dx, dy) = (at.0 - last.0, at.1 - last.1);
            *last = at;
            self.pose.yaw += -dx * DRAG_YAW;
            self.pose.pitch = (self.pose.pitch - dy * DRAG_PITCH).clamp(-MAX_PITCH, MAX_PITCH);
        }
    }

    /// The pointer let go: spring back, and fling the sparkles that hard.
    pub(super) fn release(&mut self, now: f64) -> Option<f32> {
        match self.stage {
            Stage::Dragging { .. } => self.spring_back(now),
            _ => None,
        }
    }

    fn play(&mut self, tracks: Vec<Track>, now: f64) {
        let total = tracks
            .iter()
            .map(|t| t.delay + t.duration)
            .fold(0., f64::max);
        self.stage = Stage::Playing(Gesture {
            tracks,
            start: now,
            total,
        });
    }

    fn spring_back(&mut self, now: f64) -> Option<f32> {
        let Pose {
            yaw, pitch, bob, ..
        } = self.pose;
        let back =
            |channel, from| track(channel, &[from, 0.], 0., BACK_DURATION, Easing::Overshoot);
        self.play(
            vec![
                back(Channel::Yaw, yaw),
                back(Channel::Pitch, pitch),
                back(Channel::Bob, bob),
            ],
            now,
        );
        let magnitude = (yaw + pitch).abs();
        (magnitude > 0.).then_some(magnitude)
    }

    fn idle_gesture(&mut self, now: f64) {
        if self.bag.is_empty() {
            self.bag = vec![0, 1, 2, 3, 4];
            for i in (1..self.bag.len()).rev() {
                let j = self.random.index(i + 1);
                self.bag.swap(i, j);
            }
        }
        use Channel::*;
        use Easing::*;
        let tracks = match self.bag.pop().unwrap_or(3) {
            0 => match self.random.index(4) {
                0 => vec![
                    track(Pitch, &[0., 48.], 0., 2300., EaseOutQuint),
                    track(Pitch, &[48., 0.], 2300., 500., Overshoot),
                ],
                variant => {
                    let target = if variant == 2 { -485. } else { 485. };
                    vec![
                        track(Yaw, &[0., target], 0., 3000., EaseOutQuint),
                        track(Yaw, &[target, 0.], 3000., 1000., Overshoot),
                    ]
                }
            },
            1 => vec![track(Yaw, &[0., 360.], 0., 8000., Default)],
            2 => vec![
                track(Yaw, &[0., 184.], 0., 600., EaseOut),
                track(Pitch, &[0., 50.], 0., 600., EaseOut),
                track(Yaw, &[180., 0.], 10000., 800., Overshoot),
                track(Pitch, &[60., 0.], 10000., 800., Overshoot),
                track(
                    Bob,
                    &[0., 2., -3., 2., -1., 2., -3., 2., -1., 0.],
                    0.,
                    10000.,
                    Linear,
                ),
            ],
            _ => vec![
                track(Yaw, &[0., 180.], 0., 600., Default),
                track(Yaw, &[180., 360.], 2000., 600., Default),
            ],
        };
        self.play(tracks, now);
    }
}

// `premium_star_particles.cpp`.
const PARTICLES: usize = 100;
const GLYPH_PARTICLES: usize = 75;
const LIFE_MIN: f64 = 2000.;
const LIFE_RAND: usize = 1000;
const APPEAR_MS: f64 = 200.;
const FADE_OUT: f64 = 150.;
const BOUNDS_FACTOR: f32 = 1.6;
const DRIFT_PER_MS: f32 = 4. / 660.;
const MIN_DELTA: f64 = 4.;
const MAX_DELTA: f64 = 50.;
const ROTATION_DEG_PER_SEC: [f32; 3] = [9., 7.2, 6.];
const FLING_RAMP_UP: f64 = 600.;
const FLING_TOTAL: f64 = 2000.;
pub(super) const COLOR_STEPS: usize = 20;

#[derive(Clone, Copy, Debug, Default)]
struct Particle {
    size_index: usize,
    radius_factor: f32,
    angle: f32,
    alpha: f32,
    color_index: usize,
    birth: f64,
    death: f64,
    distance: f32,
}

/// One sparkle to draw: centre from the field centre, scale of its
/// sprite, opacity, which sprite and which colour step.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spark {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub alpha: f32,
    pub size_index: usize,
    pub color_index: usize,
}

#[derive(Clone, Debug)]
pub(super) struct Sparkles {
    particles: Vec<Particle>,
    field_angle: [f32; 3],
    last: f64,
    fling: Option<(f64, f64)>,
    random: Random,
}

impl Sparkles {
    /// The sparkles around a star; `glyph` is the golden star's set.
    pub(super) fn new(now: f64, glyph: bool, seed: u64) -> Self {
        let mut this = Self {
            particles: vec![Particle::default(); if glyph { GLYPH_PARTICLES } else { PARTICLES }],
            field_angle: [0.; 3],
            last: now,
            fling: None,
            random: Random(seed | 1),
        };
        // Start mid-flight, not all at the centre.
        let mut particles = std::mem::take(&mut this.particles);
        for particle in &mut particles {
            *particle = this.create(now);
            let life = particle.death - particle.birth;
            let shift = this.random.index((life.max(1.)) as usize) as f64;
            particle.birth = now - shift;
            particle.death = particle.birth + life;
            particle.distance = DRIFT_PER_MS * shift as f32;
        }
        this.particles = particles;
        this
    }

    fn create(&mut self, now: f64) -> Particle {
        Particle {
            size_index: self.random.index(3),
            radius_factor: self.random.index(1000) as f32 / 1000.,
            angle: (self.random.index(360) as f32).to_radians(),
            alpha: (50 + self.random.index(50)) as f32 / 100.,
            color_index: self.random.index(COLOR_STEPS),
            birth: now,
            death: now + LIFE_MIN + self.random.index(LIFE_RAND) as f64,
            distance: 0.,
        }
    }

    /// `fling`: speed up for two seconds, by how hard the star was let go.
    pub(super) fn fling(&mut self, strength: f32, now: f64) {
        let top = if strength < 60. {
            5.
        } else if strength < 180. {
            9.
        } else {
            15.
        };
        self.fling = Some((now, top));
    }

    fn speed_scale(&mut self, now: f64) -> f64 {
        let Some((start, top)) = self.fling else {
            return 1.;
        };
        let elapsed = (now - start).max(0.);
        if elapsed >= FLING_TOTAL {
            self.fling = None;
            1.
        } else if elapsed < FLING_RAMP_UP {
            1. + (top - 1.) * elapsed / FLING_RAMP_UP
        } else {
            top + (1. - top) * (elapsed - FLING_RAMP_UP) / (FLING_TOTAL - FLING_RAMP_UP)
        }
    }

    /// Moves the sparkles to `now` in a field of `radius` and lists them.
    pub(super) fn frame(&mut self, now: f64, radius: f32) -> Vec<Spark> {
        let delta = (now - self.last).clamp(MIN_DELTA, MAX_DELTA);
        self.last = now;
        let step = DRIFT_PER_MS * (delta * self.speed_scale(now)) as f32;
        let bound = radius * BOUNDS_FACTOR;
        let mut particles = std::mem::take(&mut self.particles);
        for particle in &mut particles {
            if now >= particle.death {
                *particle = self.create(now);
                continue;
            }
            particle.distance += step;
            if radius > 0. && particle.radius_factor * radius + particle.distance > bound {
                *particle = self.create(now);
            }
        }
        self.particles = particles;
        for (angle, speed) in self.field_angle.iter_mut().zip(ROTATION_DEG_PER_SEC) {
            *angle = (*angle + (speed * delta as f32 / 1000.).to_radians())
                .rem_euclid(std::f32::consts::TAU);
        }
        self.particles
            .iter()
            .filter_map(|p| {
                let (age, remaining) = (now - p.birth, p.death - now);
                if age < 0. || remaining <= 0. {
                    return None;
                }
                let scale = overshoot((age / APPEAR_MS).clamp(0., 1.)) as f32;
                if scale <= 0. {
                    return None;
                }
                let radial = p.radius_factor * radius + p.distance;
                let theta = p.angle + self.field_angle.get(p.size_index).copied().unwrap_or(0.);
                Some(Spark {
                    x: radial * theta.cos(),
                    y: radial * theta.sin(),
                    scale,
                    alpha: p.alpha * (remaining / FADE_OUT).clamp(0., 1.) as f32,
                    size_index: p.size_index,
                    color_index: p.color_index,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_turns_in_and_springs_back_to_rest() {
        let mut motion = Motion::new(0., 7);
        assert_eq!(motion.frame(100.), None);
        // The entering turn: a whole turn back, flung hard.
        assert_eq!(motion.frame(ENTER_DELAY), Some(360.));
        let mut now = ENTER_DELAY;
        while now < ENTER_DELAY + BACK_DURATION + 50. {
            now += 16.;
            motion.frame(now);
        }
        assert!(matches!(motion.stage, Stage::Resting { .. }));
        assert_eq!(motion.pose().yaw, 0.);
        // Two seconds later the next idle gesture starts.
        motion.frame(now + IDLE_DELAY + 1.);
        assert!(matches!(motion.stage, Stage::Playing(_)));
    }

    #[test]
    fn drag_turns_and_clamps_pitch() {
        let mut motion = Motion::new(0., 7);
        motion.press((0., 0.));
        motion.drag((10., 1000.));
        assert_eq!(motion.pose().yaw, -5.);
        assert_eq!(motion.pose().pitch, -MAX_PITCH);
        assert!(motion.release(10.).is_some());
        assert!(matches!(motion.stage, Stage::Playing(_)));
    }

    #[test]
    fn easings_meet_their_ends() {
        for easing in [
            Easing::Linear,
            Easing::Default,
            Easing::EaseOut,
            Easing::EaseOutQuint,
            Easing::Overshoot,
        ] {
            assert!(ease(easing, 0.).abs() < 1e-3);
            assert!((ease(easing, 1.) - 1.).abs() < 1e-3);
        }
    }

    #[test]
    fn sparkles_stay_inside_their_bound() {
        let mut sparkles = Sparkles::new(0., false, 3);
        let mut now = 0.;
        for _ in 0..200 {
            now += 16.;
            for spark in sparkles.frame(now, 100.) {
                assert!(spark.x.hypot(spark.y) <= 100. * BOUNDS_FACTOR + 1.);
            }
        }
    }
}
