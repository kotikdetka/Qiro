//! The big round button of a running recording: two waves that follow the
//! voice, the circle, and the microphone that turns into Send once the
//! recording is locked. Ported from Telegram Desktop's `VoiceRecordButton`
//! and `Ui::Paint::Blob` (GPL-3.0, see THIRD_PARTY.md).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::record_press::{CENTRE, Reach};
use super::surface_reveal;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use std::f32::consts::{PI, TAU};
use std::time::Instant;

/// `historyRecordMainBlobMinRadius` / `MaxRadius`.
const CIRCLE: (f32, f32) = (23., 37.);
/// `kLevelDuration` and the times of the button's own moves, in ms.
pub(super) const LEVEL_MS: f32 = 265.;
const SHOW_MS: f32 = 120.;
const ICON_MS: f32 = 240.;
const SIDE_MS: f32 = 150.;
/// Room for the largest wave.
const AREA: f32 = 120.;
/// `kBlobAlpha`.
pub(super) const WAVE_ALPHA: f32 = 76. / 255.;

pub(super) struct Wave {
    pub(super) segments: u32,
    pub(super) min_scale: f32,
    pub(super) radius: (f32, f32),
}

/// `MinorBlobs` and `MajorBlobs`.
const MINOR: Wave = Wave {
    segments: 9,
    min_scale: 0.605_229,
    radius: (40., 47.),
};
const MAJOR: Wave = Wave {
    segments: 12,
    min_scale: 0.553_943,
    radius: (43., 50.),
};

/// How far everything around the record button has moved; stepped once a
/// frame while the bar is drawn.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Motion {
    at: Option<Instant>,
    shown: f32,
    level: f32,
    /// 1 once the pointer is outside the field.
    outside: f32,
    /// The microphone (0) turning into Send (1).
    icon: f32,
    /// How far the lock is pulled, 1 once locked.
    pub(super) lock: f32,
    /// The lock coming down as the pause button.
    pub(super) settled: f32,
    /// The buttons above it sliding in.
    pub(super) side: f32,
    /// What the waves and the waiting lock count their time in.
    turns: f32,
    idle: f32,
}

/// `value` going to `goal`, the whole way in `ms`.
pub(super) fn toward(value: f32, goal: f32, dt: f32, ms: f32) -> f32 {
    let step = dt / ms;
    value + (goal - value).clamp(-step, step)
}

impl Motion {
    /// The next frame, at `now`. With `animate` off everything is where it
    /// ends up.
    fn step(mut self, now: Instant, held: Option<Reach>, level: f32, animate: bool) -> Self {
        let dt = self
            .at
            .map_or(0., |at| now.saturating_duration_since(at).as_secs_f32())
            .min(0.1)
            * 1000.;
        self.at = Some(now);
        let free = if held.is_some() { 0. } else { 1. };
        let outside = match held {
            Some(reach) if !reach.in_field => 1.,
            _ => 0.,
        };
        if !animate {
            return Self {
                shown: 1.,
                level: 0.,
                outside,
                icon: free,
                lock: held.map_or(1., |reach| reach.lock),
                settled: free,
                side: free,
                ..self
            };
        }
        self.shown = toward(self.shown, 1., dt, SHOW_MS);
        self.level = toward(self.level, level, dt, LEVEL_MS);
        self.outside = toward(self.outside, outside, dt, SHOW_MS);
        self.icon = toward(self.icon, free, dt, ICON_MS);
        self.settled = toward(self.settled, free, dt, SHOW_MS);
        self.side = toward(self.side, free, dt, SIDE_MS);
        // `minSpeed` + `maxSpeed` · level.
        self.turns += (0.8 + 5. * self.level) * dt / 16.67;
        self.idle += 0.01 * dt / 16.67;
        self.lock = match held {
            // The lock beckons while nobody pulls it (`kAnimationThreshold`).
            Some(reach) if reach.lock < BECKON => {
                reach.lock + (BECKON - reach.lock) * (1. - self.idle.cos()) * 0.5
            }
            Some(reach) => reach.lock,
            None => 1.,
        };
        self
    }
}

const BECKON: f32 = 0.35;

/// A steady random number, 0 to 1.
fn noise(segment: u32, step: u32) -> f32 {
    let mut x = segment
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(step.wrapping_mul(0x85eb_ca6b))
        .wrapping_add(0x27d4_eb2f);
    x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ (x >> 12)).wrapping_mul(0x297a_2d39);
    x ^= x >> 15;
    (x % 1000) as f32 / 1000.
}

/// One corner of a wave: its angle and radius after `turns`.
fn corner(wave: &Wave, index: u32, turns: f32) -> (f32, f32) {
    let index = index % wave.segments;
    let seed = index + wave.segments * 31;
    let phase = turns * (0.017 + 0.003 * noise(seed, 0)) + 7. * noise(seed, 1);
    let step = phase.max(0.) as u32;
    let between = phase.fract();
    let lerp = |salt: u32| {
        let from = noise(seed + salt, step.wrapping_add(2));
        let to = noise(seed + salt, step.wrapping_add(3));
        from + (to - from) * between
    };
    let radius = wave.radius.0 + (wave.radius.1 - wave.radius.0) * lerp(0);
    let angle = TAU / wave.segments as f32 * (index as f32 + lerp(1000) * 0.05);
    (angle, radius)
}

pub(super) fn paint_wave(
    wave: &Wave,
    centre: Point<Pixels>,
    level: f32,
    shown: f32,
    turns: f32,
    color: Hsla,
    window: &mut Window,
) {
    let scale = (wave.min_scale + (1. - wave.min_scale) * level) * shown;
    let handle = 4. / 3. * (PI / (2. * wave.segments as f32)).tan();
    // A point `along` the tangent and `out` from the centre, turned.
    let place = |along: f32, out: f32, angle: f32| {
        let (sin, cos) = angle.sin_cos();
        point(
            centre.x + px((along * cos + out * sin) * scale),
            centre.y + px((along * sin - out * cos) * scale),
        )
    };
    let mut path = PathBuilder::fill();
    let (angle, radius) = corner(wave, 0, turns);
    path.move_to(place(0., radius, angle));
    for index in 0..wave.segments {
        let (a1, r1) = corner(wave, index, turns);
        let (a2, r2) = corner(wave, index + 1, turns);
        path.cubic_bezier_to(
            place(0., r2, a2),
            place(r1 * handle, r1, a1),
            place(-r2 * handle, r2, a2),
        );
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

impl QiroApp {
    /// Step the bar's motion for this frame.
    pub(super) fn record_motion(&self, cx: &mut Context<Self>) -> Motion {
        let Some(cell) = self.recording.motion() else {
            return Motion::default();
        };
        let animate = surface_reveal::animate(cx);
        let level = self
            .recording
            .voice()
            .map_or(0., |capture| capture.live_level());
        let motion = cell
            .get()
            .step(surface_reveal::now(), self.recording.held(), level, animate);
        cell.set(motion);
        // The waves follow the voice; without them only the time counts.
        self.request_animation_tick(if animate { 60 } else { 10 }, cx);
        motion
    }

    /// Where everything stands on a paused recording: nothing moves.
    pub(super) fn record_motion_ended(&self) -> Motion {
        let Some(cell) = self.recording.motion() else {
            return Motion::default();
        };
        let motion = cell.get().step(surface_reveal::now(), None, 0., false);
        cell.set(motion);
        motion
    }

    /// The waves, the circle and its glyph, over the bar's right end.
    pub(super) fn record_circle(&self, motion: Motion, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let fill = super::glass::mix(theme.primary, super::danger().into(), motion.outside);
        let on_fill = theme.primary_foreground;
        let animate = surface_reveal::animate(cx);
        let free = self.recording.held().is_none();
        let video = self.recording.video().is_some();
        let (glyph, scale) = (
            motion.icon >= 0.5,
            ((TAU * motion.icon).cos() + 1.) / 2. * motion.shown,
        );
        let icon = if glyph {
            Icon::new(gpui_kit::assets::IconName::Send)
        } else if video {
            Icon::empty().path("icons/record-round.svg")
        } else {
            Icon::empty().path("icons/record-mic.svg")
        };
        let label = tr(keys::Q_CORE_SEND_RECORDING);
        div()
            .absolute()
            .right(px(CENTRE.0 - AREA / 2.))
            .bottom(px(CENTRE.1 - AREA / 2.))
            .size(px(AREA))
            .flex()
            .items_center()
            .justify_center()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        let centre = bounds.center();
                        if animate {
                            let color = fill.opacity(WAVE_ALPHA);
                            for wave in [&MAJOR, &MINOR] {
                                paint_wave(
                                    wave,
                                    centre,
                                    motion.level,
                                    motion.shown,
                                    motion.turns,
                                    color,
                                    window,
                                );
                            }
                        }
                        let radius =
                            px((CIRCLE.0 + (CIRCLE.1 - CIRCLE.0) * motion.level) * motion.shown);
                        let circle = Bounds::new(
                            centre - point(radius, radius),
                            size(radius * 2., radius * 2.),
                        );
                        window.paint_quad(gpui_kit::fill(circle, fill).corner_radii(radius));
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .id("send-record")
                    .relative()
                    .size(px(CIRCLE.0 * 2.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        icon.size(px(if glyph { 21.33 } else { 24. } * scale))
                            .text_color(on_fill),
                    )
                    .when(free, |button| {
                        button
                            .occlude()
                            .cursor_pointer()
                            .role(gpui_kit::Role::Button)
                            .aria_label(label)
                            .tab_index(0)
                            .tooltip(move |window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(label).build(window, cx)
                            })
                            .on_click(
                                cx.listener(|this, _, window, cx| this.send_recording(window, cx)),
                            )
                    }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{BECKON, Instant, MINOR, Motion, Reach, corner};
    use std::time::Duration;

    const IN_FIELD: Option<Reach> = Some(Reach {
        in_field: true,
        lock: 0.,
    });

    #[test]
    fn the_waves_grow_with_the_voice_and_settle_after_it() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut motion = Motion::default().step(at(0), IN_FIELD, 1., true);
        assert_eq!(motion.level, 0.);
        for frame in 1..=20 {
            motion = motion.step(at(frame * 16), IN_FIELD, 1., true);
        }
        assert_eq!((motion.level, motion.shown), (1., 1.));
        for frame in 21..=40 {
            motion = motion.step(at(frame * 16), IN_FIELD, 0., true);
        }
        assert_eq!(motion.level, 0.);
        assert!(motion.lock <= BECKON);
    }

    #[test]
    fn a_wave_moves_without_jumps() {
        for index in 0..MINOR.segments {
            for step in 0..2000 {
                let turns = step as f32;
                let (_, from) = corner(&MINOR, index, turns);
                let (_, to) = corner(&MINOR, index, turns + 1.);
                assert!((from - to).abs() < 0.3, "{index} at {turns}: {from} {to}");
            }
        }
    }

    #[test]
    fn letting_go_ends_locked_at_once_without_motion() {
        let motion = Motion::default().step(Instant::now(), None, 1., false);
        assert_eq!(
            (motion.icon, motion.lock, motion.settled, motion.side),
            (1., 1., 1., 1.)
        );
    }
}
