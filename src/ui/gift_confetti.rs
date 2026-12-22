//! Confetti over the chat when a received gift comes on screen (Telegram
//! Desktop `Ui::FireworksAnimation`): circles and sticks fly in from both
//! sides, then more fall from the top. There are over three times as many as
//! there, in the four colours of Telegram for iOS.
//!
//! It plays once per gift while Qiro runs. The whole burst follows from its
//! seed and its age, so nothing is stepped between frames.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::*;
use qiro::ids::ChatMessage;
use qiro::power_saving::{self, Flag};
use qiro::telegram::envelope::{MessageContent, ServiceAction};
use std::collections::HashSet;
use std::time::Instant;

/// The field the particles move in; it is stretched over the chat.
const WIDTH: f32 = 480.;
const HEIGHT: f32 = 320.;
const FLYING: usize = 200;
const FALLING: usize = 100;
/// One step of the motion, in milliseconds.
const STEP_MS: u128 = 16;
/// Every particle is gone long before this many steps.
const MAX_STEPS: u128 = 1000;
/// A stick's thickness.
const STICK: f32 = 3.;
const SWAY: f32 = 0.5;
const DRAG: f32 = 0.05;
const COLORS: [u32; 4] = [0x56CE6B, 0xCD89D0, 0x1E9AFF, 0xFF8724];

/// The confetti of one history view.
#[derive(Default)]
pub(super) struct GiftConfetti {
    /// Gifts that had their burst.
    seen: HashSet<ChatMessage>,
    /// The latest burst; it draws nothing once its particles are gone.
    burst: Option<Burst>,
}

struct Burst {
    gift: ChatMessage,
    started: Instant,
}

#[derive(Clone, Copy)]
enum Shape {
    Circle,
    /// A stick turned by this many degrees.
    Stick(f32),
}

#[derive(Clone, Copy, PartialEq)]
enum Sway {
    Right,
    Left,
}

#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    color: u32,
    shape: Shape,
    /// Which way it sways once it stopped flying sideways.
    first_sway: Sway,
    sway: Option<Sway>,
}

/// xorshift64: the same gift always bursts the same way.
struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn coin(&mut self) -> bool {
        self.next() < 0.5
    }
}

impl Particle {
    fn new(random: &mut Random, falling: bool) -> Self {
        let color = COLORS
            .get((random.next() * COLORS.len() as f32) as usize)
            .copied()
            .unwrap_or(0x56CE6B);
        let (shape, size) = if random.coin() {
            (Shape::Stick(random.next() * 360.), 7. + random.next() * 4.)
        } else {
            (Shape::Circle, 8. + random.next() * 6.)
        };
        let first_sway = if random.coin() {
            Sway::Right
        } else {
            Sway::Left
        };
        let still = Self {
            x: 5. + random.next() * (WIDTH - 10.),
            y: -random.next() * HEIGHT * 1.2,
            vx: 0.,
            vy: 0.,
            size,
            color,
            shape,
            first_sway,
            sway: Some(first_sway),
        };
        if falling {
            return still;
        }
        let outside = 4. + random.next() * 10.;
        let speed = 1.2 + random.next() * 4.;
        let (x, vx) = if random.coin() {
            (WIDTH + outside, -speed)
        } else {
            (-outside, speed)
        };
        Self {
            x,
            y: HEIGHT / 8. + random.next() * HEIGHT / 2.,
            vx,
            vy: -(4. + random.next() * 4.),
            sway: None,
            ..still
        }
    }

    /// One step; true when the particle just turned from rising to falling.
    fn step(&mut self, gravity: f32) -> bool {
        self.x += self.vx;
        self.y += self.vy;
        match self.sway {
            Some(Sway::Right) => {
                self.vx += SWAY * DRAG;
                if self.vx >= SWAY {
                    self.sway = Some(Sway::Left);
                }
            }
            Some(Sway::Left) => {
                self.vx -= SWAY * DRAG;
                if self.vx <= -SWAY {
                    self.sway = Some(Sway::Right);
                }
            }
            None if self.vx.abs() <= DRAG => {
                self.vx = 0.;
                self.sway = Some(self.first_sway);
            }
            None => self.vx -= DRAG * self.vx.signum(),
        }
        let rising = self.vy < -SWAY;
        self.vy += if rising { 1. } else { gravity } / 3.;
        if let Shape::Stick(angle) = &mut self.shape {
            *angle = (*angle + 10.) % 360.;
        }
        rising && self.vy > -SWAY
    }
}

/// The particles in the air `steps` after the start; empty once it is over.
fn particles_at(seed: u64, steps: u128) -> Vec<Particle> {
    if steps > MAX_STEPS {
        return Vec::new();
    }
    let mut random = Random(seed | 1);
    let mut particles: Vec<_> = (0..FLYING)
        .map(|_| Particle::new(&mut random, false))
        .collect();
    let mut turned = 0;
    let mut gravity = 1.;
    for _ in 0..steps {
        for particle in &mut particles {
            turned += usize::from(particle.step(gravity));
        }
        particles.retain(|particle| particle.y < HEIGHT);
        if turned >= FLYING / 2 && gravity > 0.2 {
            if gravity == 1. {
                particles.extend((0..FALLING).map(|_| Particle::new(&mut random, true)));
            }
            gravity = f32::max(gravity - 0.15, 0.2);
        }
    }
    particles
}

fn paint(particles: &[Particle], area: Bounds<Pixels>, window: &mut Window) {
    for particle in particles {
        let at = area.origin
            + point(
                area.size.width * (particle.x / WIDTH),
                area.size.height * (particle.y / HEIGHT),
            );
        let color = rgb(particle.color);
        match particle.shape {
            Shape::Circle => {
                let side = px(particle.size);
                window.paint_quad(
                    fill(Bounds::new(at, size(side, side)), color).corner_radii(side / 2.),
                );
            }
            Shape::Stick(angle) => {
                let (sin, cos) = angle.to_radians().sin_cos();
                let end = at + point(px(cos * particle.size), px(sin * particle.size));
                let mut path = PathBuilder::stroke(px(STICK));
                path.move_to(at);
                path.line_to(end);
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
                // Its round ends.
                for tip in [at, end] {
                    let corner = tip - point(px(STICK / 2.), px(STICK / 2.));
                    window.paint_quad(
                        fill(Bounds::new(corner, size(px(STICK), px(STICK))), color)
                            .corner_radii(px(STICK / 2.)),
                    );
                }
            }
        }
    }
}

/// Whether `content` is a present someone sends to someone.
fn is_present(content: &MessageContent) -> bool {
    super::premium_ui::gift_card_of(content).is_some_and(|(action, _)| {
        matches!(
            action,
            ServiceAction::Gift { .. }
                | ServiceAction::UpgradedGift { .. }
                | ServiceAction::GiftedPremium { .. }
                | ServiceAction::GiftedStars { .. }
                | ServiceAction::PremiumGiftCode { .. }
        )
    })
}

impl QiroApp {
    /// An invisible child for the row of a received gift that had no burst
    /// yet: it starts the burst once the row is really on screen.
    pub(super) fn gift_confetti_trigger(
        &self,
        gift: ChatMessage,
        outgoing: bool,
        content: &MessageContent,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if outgoing || !is_present(content) || self.history.gift_confetti.seen.contains(&gift) {
            return None;
        }
        let app = self.scoped_app(cx);
        Some(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    if window.content_mask().bounds.contains(&bounds.center()) {
                        // window-scope: `scoped_app` names the row's window.
                        // screen-scope: and the account it was drawn for.
                        cx.defer(move |cx| {
                            let _ = app.update(cx, |this, cx| this.burst_gift(gift, cx));
                        });
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full()
            .into_any_element(),
        )
    }

    fn burst_gift(&mut self, gift: ChatMessage, cx: &mut Context<Self>) {
        if !self.history.gift_confetti.seen.insert(gift)
            || power_saving::on(Flag::ChatEffects)
            || power_saving::reduce_motion_now()
        {
            return;
        }
        self.history.gift_confetti.burst = Some(Burst {
            gift,
            started: Instant::now(),
        });
        cx.notify();
    }

    /// The running burst of the shown chat, over its history. Asks for
    /// frames only while particles are in the air.
    pub(super) fn gift_confetti_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let burst = self.history.gift_confetti.burst.as_ref()?;
        let shown = self.session().and_then(|session| session.open_chat_id());
        if shown != Some(burst.gift.chat) {
            return None;
        }
        let age = super::motion::elapsed_since(burst.started, Instant::now());
        let seed = (burst.gift.message.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let particles = particles_at(seed, age.as_millis() / STEP_MS);
        if particles.is_empty() {
            return None;
        }
        self.request_animation_tick(60, cx);
        Some(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let mask = Some(ContentMask::rect(bounds));
                    window.with_content_mask(mask, |window| paint(&particles, bounds, window));
                },
            )
            .absolute()
            .inset_0()
            .size_full()
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui_kit::*` carries gpui's own `test` macro; keep Rust's.
    use std::prelude::v1::test;

    #[test]
    fn a_burst_flies_in_from_the_sides_then_falls_and_ends() {
        for seed in [1, 42, u64::MAX] {
            let start = particles_at(seed, 0);
            assert_eq!(start.len(), FLYING);
            assert!(start.iter().all(|p| p.x < 0. || p.x > WIDTH));
            // The second wave joins, so more are in the air than at first.
            let most = (0..MAX_STEPS).map(|s| particles_at(seed, s).len()).max();
            assert!(most > Some(FLYING));
            assert!(particles_at(seed, MAX_STEPS).is_empty());
        }
    }
}
