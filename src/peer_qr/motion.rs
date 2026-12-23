//! The card's motion (tdesktop `peer_qr_surface.cpp`): the code blooms
//! from the middle, the plane flies into its disc and then rolls while
//! streaks run past it, a new link sweeps up through the old one in dust,
//! and new colors spread from the card as a wave. Pure math: times are in
//! milliseconds, lengths in the caller's units.

use super::appearance::PeerQrColors;
use super::color::{Rgb, Rgba, mix_lab};
use super::pattern::hash;
use std::f64::consts::{PI, SQRT_2};

pub const BLOOM_MS: f64 = 800.;
const BLOOM_SPREAD: f64 = 0.6;
pub const FLY_IN_MS: f64 = 500.;
const LOOP_MS: f64 = 900.;
const FLY_IN_OFFSET: f64 = 0.55;
const FLY_IN_SCALE: f64 = 0.5;
const PLANE_MIN_WIDTH: f64 = 0.44;
const PLANE_TURN: f64 = 8.6;
/// The plane rolls about a line at this angle (degrees) through
/// [`PLANE_ANCHOR`], and is drawn around [`PLANE_CENTER`]; both are shares
/// of the disc's box.
pub const PLANE_AXIS_ANGLE: f64 = 35.;
pub const PLANE_ANCHOR: (f64, f64) = (0.452, 0.394);
pub const PLANE_CENTER: (f64, f64) = (0.46, 0.525);

pub const STREAK_ALPHA: f64 = 0.18;
pub const STREAK_WIDTH: f64 = 0.05;
const STREAK_LENGTH: f64 = 0.45;
const STREAK_TRAVEL: f64 = 2.5;
const STREAK_SOURCE_ANGLE: f64 = 39.;
const STREAK_SOURCE_DISTANCE: f64 = 2.5;
const STREAK_LANES: [f64; 5] = [-0.78, -0.58, 0.66, -0.38, 0.80];

/// A new link waits this long, then sweeps up over [`SWAP_TRAVEL_MS`].
pub const SWAP_DELAY_MS: f64 = 40.;
pub const SWAP_MS: f64 = 450.;
const SWAP_TRAVEL_MS: f64 = 350.;
const DUST_LIFE_MS: f64 = 100.;
pub const DUST_PER_MODULE: u32 = 3;
const DUST_SIZE: (f64, f64) = (0.35, 0.7);
const DUST_RISE: (f64, f64) = (0.6, 1.2);
const DUST_DRIFT: f64 = 0.5;

pub const BOUNCE_MS: f64 = 320.;
const BOUNCE_PEAK: f64 = 1.03;
const BOUNCE_TROUGH: f64 = 0.995;
const BOUNCE_PEAK_AT: f64 = 0.25;
const BOUNCE_TROUGH_AT: f64 = 0.6;
pub const DIP_MS: f64 = 360.;
const DIP_DEPTH: f64 = 0.03;

pub const WAVE_MS: f64 = 600.;
const WAVE_POWER: f64 = 2.4;
const WAVE_OVERSHOOT: f64 = 71.;
const WAVE_BLEND: f64 = 190.;
const WAVE_GLOW_ALPHA: f64 = 0.38;
const WAVE_GLOW_WIDTH: (f64, f64) = (107., 67.);
const WAVE_TINT_MIX: f64 = 0.55;

/// `anim::easeOutCubic`.
pub fn ease_out_cubic(t: f64) -> f64 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

/// `anim::sineInOut`.
fn sine_in_out(t: f64) -> f64 {
    (1. - (PI * t.clamp(0., 1.)).cos()) / 2.
}

/// How grown the module at `(column, row)` of a `size` grid is when the
/// bloom is `bloom` through: the middle first, the corners last.
pub fn bloom_value(size: usize, column: usize, row: usize, bloom: f64) -> f64 {
    let middle = size as f64 / 2.;
    let corner = (middle - 0.5).hypot(middle - 0.5).max(f64::MIN_POSITIVE);
    let distance = (column as f64 + 0.5 - middle).hypot(row as f64 + 0.5 - middle) / corner;
    ((bloom - BLOOM_SPREAD * distance) / (1. - BLOOM_SPREAD)).clamp(0., 1.)
}

/// The plane in its disc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// How far off its place it is, right and down, over the disc's radius.
    pub shift: (f64, f64),
    pub scale: f64,
    /// Its width across the roll axis: 1 is flat.
    pub width: f64,
    /// Degrees, clockwise.
    pub rotation: f64,
    pub opacity: f64,
    /// The streaks' strength, and how far along their run they are.
    pub streaks: f64,
    pub travel: f64,
}

impl Plane {
    /// The still plane: reduced motion and the saved image.
    pub const STILL: Plane = Plane {
        shift: (0., 0.),
        scale: 1.,
        width: 1.,
        rotation: 0.,
        opacity: 1.,
        streaks: 0.,
        travel: 0.,
    };

    /// tdesktop `ComputePlaneState`.
    pub fn at(elapsed: f64) -> Plane {
        let travel = (elapsed % LOOP_MS) / LOOP_MS;
        if elapsed < FLY_IN_MS {
            let progress = (elapsed / FLY_IN_MS).clamp(0., 1.);
            let eased = ease_out_cubic(progress);
            let offset = FLY_IN_OFFSET * (1. - eased) / SQRT_2;
            return Plane {
                shift: (-offset, offset),
                scale: FLY_IN_SCALE + (1. - FLY_IN_SCALE) * eased,
                opacity: (2. * progress).min(1.),
                streaks: progress,
                travel,
                ..Plane::STILL
            };
        }
        let phase = ((elapsed - FLY_IN_MS) % LOOP_MS) / LOOP_MS;
        let roll = (1. - (2. * PI * phase).cos()) / 2.;
        Plane {
            width: 1. - (1. - PLANE_MIN_WIDTH) * roll,
            rotation: -PLANE_TURN * roll,
            streaks: 1.,
            travel,
            ..Plane::STILL
        }
    }
}

/// The streaks' ends around the disc's middle, over its radius. They share
/// one vanishing point, so no two cross in the disc.
pub fn streaks(travel: f64) -> [[(f64, f64); 2]; STREAK_LANES.len()] {
    let angle = STREAK_SOURCE_ANGLE.to_radians();
    let source = (
        angle.cos() * STREAK_SOURCE_DISTANCE,
        -angle.sin() * STREAK_SOURCE_DISTANCE,
    );
    let mut index = 0.;
    STREAK_LANES.map(|lane| {
        let lane = angle + (lane / STREAK_SOURCE_DISTANCE).asin();
        let along = (lane.cos(), -lane.sin());
        let reach = source.0 * along.0 + source.1 * along.1;
        let t = (travel + index / STREAK_LANES.len() as f64).fract();
        index += 1.;
        let end = |half: f64| {
            let run = STREAK_TRAVEL * (0.5 - t) + half - reach;
            (source.0 + along.0 * run, source.1 + along.1 * run)
        };
        [end(-STREAK_LENGTH / 2.), end(STREAK_LENGTH / 2.)]
    })
}

/// How much of the code, from the bottom up, already shows the new link.
pub fn swap_travel(elapsed: f64) -> f64 {
    (elapsed / SWAP_TRAVEL_MS).clamp(0., 1.)
}

/// The dust of `row` in a `size` grid: its age as a share of its life,
/// once the front has passed and until it is gone.
pub fn dust_age(size: usize, row: usize, elapsed: f64) -> Option<f64> {
    let release = SWAP_TRAVEL_MS * (1. - (row as f64 + 0.5) / size as f64);
    let age = (elapsed - release) / DUST_LIFE_MS;
    (0. ..1.).contains(&age).then_some(age)
}

/// One speck, in modules: its middle and diameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speck {
    pub x: f64,
    pub y: f64,
    pub size: f64,
}

/// Speck `index` of the module at `(column, row)`, `age` through its life.
pub fn speck(size: usize, column: usize, row: usize, index: u32, age: f64) -> Speck {
    let mut seed = ((row as u32) << 16) | ((column as u32) << 4) | index;
    let mut random = || {
        seed = hash(seed.wrapping_add(0x9E37_79B9));
        f64::from(seed) / 4_294_967_296.
    };
    let between = |(from, till): (f64, f64), at: f64| from + (till - from) * at;
    let x = column as f64 + random();
    let y = row as f64 + random();
    let diameter = between(DUST_SIZE, random());
    let rise = between(DUST_RISE, random());
    let drift = DUST_DRIFT * (2. * random() - 1.);
    Speck {
        x: x + drift * age,
        y: y - rise * size as f64 * age * DUST_LIFE_MS / SWAP_TRAVEL_MS,
        size: diameter,
    }
}

/// The card's scale `elapsed` after a new link or new colors (tdesktop
/// `PeerQrBounceScale`).
pub fn bounce_scale(elapsed: f64) -> f64 {
    let t = elapsed / BOUNCE_MS;
    let phase = |from: f64, till: f64| (t - from) / (till - from);
    if !(0. ..1.).contains(&t) {
        1.
    } else if t <= BOUNCE_PEAK_AT {
        1. + (BOUNCE_PEAK - 1.) * ease_out_cubic(phase(0., BOUNCE_PEAK_AT))
    } else if t <= BOUNCE_TROUGH_AT {
        BOUNCE_PEAK
            + (BOUNCE_TROUGH - BOUNCE_PEAK) * sine_in_out(phase(BOUNCE_PEAK_AT, BOUNCE_TROUGH_AT))
    } else {
        BOUNCE_TROUGH + (1. - BOUNCE_TROUGH) * sine_in_out(phase(BOUNCE_TROUGH_AT, 1.))
    }
}

/// The card's scale `elapsed` after new emoji were picked.
pub fn dip_scale(elapsed: f64) -> f64 {
    let t = elapsed / DIP_MS;
    if (0. ..1.).contains(&t) {
        1. - DIP_DEPTH * (PI * t).sin()
    } else {
        1.
    }
}

/// One frame of new colors spreading from the card's middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    /// Inside it the new backdrop shows.
    pub radius: f64,
    pub glow_alpha: f64,
    /// Half the glowing ring's width, to each side of `radius`.
    pub glow_half: f64,
    /// How far the controls' colors have turned.
    pub blend: f64,
}

impl Wave {
    /// `farthest` is the way from the card's middle to the box's farthest
    /// corner. `None` once it has passed.
    pub fn at(elapsed: f64, farthest: f64) -> Option<Wave> {
        let t = elapsed / WAVE_MS;
        if !(0. ..1.).contains(&t) {
            return None;
        }
        let radius = (farthest + WAVE_OVERSHOOT) * (1. - (1. - t).powf(WAVE_POWER));
        Some(Wave {
            radius,
            glow_alpha: WAVE_GLOW_ALPHA * (1. - t),
            glow_half: (WAVE_GLOW_WIDTH.0 + (WAVE_GLOW_WIDTH.1 - WAVE_GLOW_WIDTH.0) * t) / 2.,
            blend: ease_out_cubic(radius / WAVE_BLEND),
        })
    }
}

/// The glowing ring's color for a backdrop's `center`.
pub fn wave_tint(center: Rgb) -> Rgb {
    mix_lab(center, Rgb::WHITE, WAVE_TINT_MIX)
}

/// tdesktop `MixColors`.
pub fn mix_colors(a: &PeerQrColors, b: &PeerQrColors, ratio: f64) -> PeerQrColors {
    let faded = |a: Rgba, b: Rgba| {
        Rgba::new(
            mix_lab(a.rgb, b.rgb, ratio),
            a.alpha + (b.alpha - a.alpha) * ratio as f32,
        )
    };
    PeerQrColors {
        ink: mix_lab(a.ink, b.ink, ratio),
        foreground: mix_lab(a.foreground, b.foreground, ratio),
        control: faded(a.control, b.control),
        glass: faded(a.glass, b.glass),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bloom_runs_from_the_middle_to_the_corners() {
        assert_eq!(bloom_value(25, 12, 12, 0.), 0.);
        assert_eq!(bloom_value(25, 12, 12, 0.4), 1.);
        assert_eq!(bloom_value(25, 0, 0, 0.6), 0.);
        assert_eq!(bloom_value(25, 0, 0, 1.), 1.);
    }

    #[test]
    fn the_plane_lands_and_rolls_back_flat() {
        let start = Plane::at(0.);
        assert_eq!((start.scale, start.opacity), (0.5, 0.));
        assert!(start.shift.0 < 0. && start.shift.1 > 0.);
        let landed = Plane::at(FLY_IN_MS);
        assert_eq!(
            (landed.shift, landed.scale, landed.width),
            ((0., 0.), 1., 1.)
        );
        let rolled = Plane::at(FLY_IN_MS + LOOP_MS / 2.);
        assert!((rolled.width - PLANE_MIN_WIDTH).abs() < 1e-9);
        assert!((rolled.rotation + PLANE_TURN).abs() < 1e-9);
    }

    #[test]
    fn streaks_keep_their_length_and_run_away_from_the_source() {
        for (now, later) in streaks(0.1).iter().zip(streaks(0.15).iter()) {
            let [from, till] = *now;
            let length = (till.0 - from.0).hypot(till.1 - from.1);
            assert!((length - STREAK_LENGTH).abs() < 1e-9);
            assert!(later[0].0 < from.0 && later[0].1 > from.1);
        }
    }

    #[test]
    fn dust_leaves_the_bottom_row_first() {
        assert!(dust_age(25, 24, 10.).is_some());
        assert_eq!(dust_age(25, 0, 10.), None);
        assert!(dust_age(25, 0, SWAP_TRAVEL_MS).is_some());
        assert_eq!(dust_age(25, 0, SWAP_MS), None);
        let (young, old) = (speck(25, 3, 9, 1, 0.), speck(25, 3, 9, 1, 0.9));
        assert!(old.y < young.y && old.size == young.size);
    }

    #[test]
    fn the_card_comes_to_rest() {
        assert!((bounce_scale(BOUNCE_MS * BOUNCE_PEAK_AT) - BOUNCE_PEAK).abs() < 1e-9);
        assert!(dip_scale(DIP_MS / 2.) < 0.98);
        assert_eq!((bounce_scale(-1.), dip_scale(-1.)), (1., 1.));
        assert_eq!((bounce_scale(BOUNCE_MS), dip_scale(DIP_MS)), (1., 1.));
    }

    #[test]
    fn the_wave_grows_past_the_box_and_ends() {
        let start = Wave::at(0., 300.).map(|wave| (wave.radius, wave.blend));
        assert_eq!(start, Some((0., 0.)));
        assert!(Wave::at(WAVE_MS * 0.9, 300.).is_some_and(|wave| wave.radius > 300.));
        assert_eq!(Wave::at(WAVE_MS, 300.), None);
    }
}
