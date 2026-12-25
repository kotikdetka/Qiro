//! What drifts behind the phone of a Premium feature's preview: sparkles,
//! the feature's own icons, falling hex digits, speed lines or greetings.
//! Carried over from Telegram Desktop `ui/effects/premium_promo_particles.cpp`
//! and `ui/effects/drifting_particles.cpp` (GPL-3.0-or-later, see
//! THIRD_PARTY.md).
//!
//! The field is pure state moved by a clock the painter hands in; all
//! coordinates are pixels from the stage's top left corner.

use super::star_motion::Random;
use gpui_kit::*;
use qiro::premium_hub::PremiumFeature;
use qiro::premium_hub::promo::PromoFeature;
use std::f32::consts::{PI, TAU};
use std::time::Instant;

const ICONS: usize = 40;
const STARS: usize = 400;
const LINES: usize = 200;
const WORDS: usize = 25;
/// `kSpeedBase * kStarsSpeedScale / kSpeedDivider`, px a millisecond.
const DRIFT: f32 = 4. * 4. / 660.;
const LINE_SPEED: f32 = 4. / 660. * 150.;
const CELL: f32 = 16.;
const HELLO_FONT: f32 = 24.;

/// A rectangle in stage pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Area {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

impl Area {
    fn inset(self, x: f32, y: f32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            w: (self.w - 2. * x).max(0.),
            h: (self.h - 2. * y).max(0.),
        }
    }

    fn center(self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }

    fn contains(self, (x, y): (f32, f32)) -> bool {
        x >= self.x && y >= self.y && x <= self.x + self.w && y <= self.y + self.h
    }

    fn random(self, random: &mut Random) -> (f32, f32) {
        (
            self.x + self.w * random.unit(),
            self.y + self.h * random.unit(),
        )
    }
}

/// Which particles a feature has (`PromoParticles`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Set {
    Stars,
    Matrix,
    SpeedLines,
    Hello,
    Chats,
    Emoji,
    Ads,
    Userpics,
    Tags,
    Formatting,
    Badge,
}

fn set_of(feature: PromoFeature) -> Set {
    use PremiumFeature as P;
    let PromoFeature::Premium(feature) = feature else {
        return Set::Stars;
    };
    match feature {
        P::IncreasedUploadFileSize => Set::Matrix,
        P::ImprovedDownloadSpeed => Set::SpeedLines,
        P::RealTimeChatTranslation => Set::Hello,
        P::AdvancedChatManagement => Set::Chats,
        P::CustomEmoji | P::UniqueReactions => Set::Emoji,
        P::DisabledAds => Set::Ads,
        P::AnimatedProfilePhoto => Set::Userpics,
        P::SavedMessagesTags => Set::Tags,
        P::RichMessages => Set::Formatting,
        P::ProfileBadge => Set::Badge,
        _ => Set::Stars,
    }
}

#[derive(Clone, Copy)]
struct Sprite {
    path: &'static str,
    side: f32,
    turned: bool,
    /// The sprite's own opacity and the most a particle multiplies it by.
    ink: f32,
    most: f32,
}

const fn bright(path: &'static str, side: f32, turned: bool) -> Sprite {
    Sprite {
        path,
        side,
        turned,
        ink: 90. / 255.,
        most: 1.,
    }
}

const fn icon(path: &'static str, side: f32) -> Sprite {
    Sprite {
        path,
        side,
        turned: true,
        ink: 30. / 255.,
        most: 120. / 255.,
    }
}

const fn upright(path: &'static str, side: f32) -> Sprite {
    Sprite {
        turned: false,
        ..icon(path, side)
    }
}

const SPARKLE: &str = "icons/premium/sparkle.svg";
const BADGE_STAR: &str = "icons/premium/badge-star.svg";

fn sprites(set: Set) -> &'static [Sprite] {
    match set {
        Set::Stars => {
            &const {
                [
                    bright(SPARKLE, 4., false),
                    bright(SPARKLE, 12., false),
                    bright(SPARKLE, 10., false),
                ]
            }
        }
        Set::Chats => {
            &const {
                [
                    icon("icons/premium/folder.svg", 14.),
                    icon("icons/premium/bubble.svg", 16.),
                    icon("icons/premium/settings.svg", 15.),
                ]
            }
        }
        Set::Emoji => {
            &const {
                [
                    icon("icons/premium/smile1.svg", 14.),
                    icon("icons/premium/smile2.svg", 16.),
                    icon("icons/premium/like.svg", 15.),
                ]
            }
        }
        Set::Ads => {
            &const {
                [
                    icon("icons/premium/adsbubble.svg", 14.),
                    icon("icons/premium/like.svg", 18.),
                    icon("icons/premium/noads.svg", 18.),
                ]
            }
        }
        Set::Userpics => {
            &const {
                [
                    icon("icons/premium/video2.svg", 14.),
                    icon("icons/premium/video.svg", 16.),
                    icon("icons/premium/user.svg", 15.),
                ]
            }
        }
        Set::Tags => {
            &const {
                [
                    icon("icons/premium/tag.svg", 14.),
                    icon("icons/premium/check.svg", 18.),
                    icon("icons/premium/star.svg", 18.),
                ]
            }
        }
        Set::Formatting => {
            &const {
                [
                    upright("icons/premium/list.svg", 14.),
                    upright("icons/premium/math.svg", 18.),
                    upright("icons/premium/table.svg", 18.),
                    upright("icons/premium/superscript.svg", 18.),
                    upright("icons/premium/bold.svg", 18.),
                    upright("icons/premium/code.svg", 18.),
                ]
            }
        }
        Set::Badge => {
            &const {
                [
                    bright(SPARKLE, 14., false),
                    bright(BADGE_STAR, 16., true),
                    bright(BADGE_STAR, 15., true),
                ]
            }
        }
        Set::Matrix | Set::SpeedLines | Set::Hello => &[],
    }
}

/// `HelloWords`.
const HELLO: [&str; 49] = [
    "Hello",
    "Привіт",
    "Привет",
    "Bonjour",
    "Hola",
    "Ciao",
    "Olá",
    "여보세요",
    "你好",
    "Salve",
    "Sveiki",
    "Halo",
    "გამარჯობა",
    "Hallå",
    "Salam",
    "Tere",
    "Dia dhuit",
    "こんにちは",
    "Сайн уу",
    "Bongu",
    "Ahoj",
    "γεια",
    "Zdravo",
    "नमस्ते",
    "Habari",
    "Hallo",
    "ជំរាបសួរ",
    "مرحبًا",
    "ನಮಸ್ಕಾರ",
    "Салам",
    "Silav li wir",
    "سڵاو",
    "Kif inti",
    "Talofa",
    "Thobela",
    "हॅलो",
    "ሰላም",
    "Здраво",
    "ഹലോ",
    "ہیلو",
    "ꯍꯦꯜꯂꯣ",
    "Alô",
    "வணக்கம்",
    "Mhoro",
    "Moni",
    "Alo",
    "สวัสดี",
    "Salom",
    "Բարեւ",
];

/// One particle that drifts away from the centre.
#[derive(Clone, Copy, Default)]
struct Drifting {
    sprite: usize,
    at: (f32, f32),
    toward: (f32, f32),
    turn: f32,
    alpha: f32,
    born: f64,
    dies: f64,
}

#[derive(Clone, Copy)]
struct Drop {
    y: usize,
    length: usize,
    stepped: f64,
}

#[derive(Clone, Copy, Default)]
struct Digit {
    shown: usize,
    next: usize,
    next_at: f64,
}

#[derive(Clone, Default)]
struct Column {
    drops: Vec<Drop>,
    digits: Vec<Digit>,
}

#[derive(Clone, Copy, Default)]
struct Word {
    text: &'static str,
    at: (f32, f32),
    scale: f32,
    alpha: f32,
    born: f64,
    lasts: f64,
}

enum Kind {
    Drift {
        sprites: &'static [Sprite],
        items: Vec<Drifting>,
        /// Radians each sprite's particles have gone round the centre.
        orbit: Vec<f32>,
        orbits: bool,
        /// Sparkles spawn round the phone; icons spread over the stage.
        around: bool,
    },
    Matrix(Vec<Column>),
    Lines {
        items: Vec<Drifting>,
        /// The clip's progress sets the pace.
        pace: f32,
    },
    Hello(Vec<Word>),
}

/// What to draw this frame.
pub(super) enum Mark {
    Icon {
        path: &'static str,
        side: f32,
        at: (f32, f32),
        scale: f32,
        turn: f32,
        alpha: f32,
    },
    Line {
        from: (f32, f32),
        to: (f32, f32),
    },
    Text {
        text: SharedString,
        size: f32,
        at: (f32, f32),
        scale: f32,
        alpha: f32,
    },
}

/// The particles of one feature's preview.
pub(in crate::ui) struct PromoParticles {
    pub(super) feature: PromoFeature,
    kind: Kind,
    stage: Area,
    phone: Area,
    random: Random,
    last: f64,
    clock: Instant,
}

/// The farthest of ten tries from everything in `taken` (`spread`).
fn farthest(
    random: &mut Random,
    taken: impl Fn((f32, f32)) -> f32,
    mut pick: impl FnMut(&mut Random) -> (f32, f32),
) -> (f32, f32) {
    let mut best = pick(random);
    let mut distance = 0.;
    for _ in 0..10 {
        let candidate = pick(random);
        let near = taken(candidate);
        if near > distance {
            distance = near;
            best = candidate;
        }
    }
    best
}

fn squared(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

/// The unit vector from `from` to `to`.
fn direction(from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    let angle = (to.1 - from.1).atan2(to.0 - from.0);
    (angle.cos(), angle.sin())
}

fn overshoot(progress: f32) -> f32 {
    let t = progress - 1.;
    t * t * (3. * t + 2.) + 1.
}

impl PromoParticles {
    /// A field of its own look each time.
    pub(super) fn started(feature: PromoFeature) -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(7, |since| since.as_nanos() as u64);
        Self::new(feature, seed)
    }

    /// Milliseconds since the field was made.
    pub(super) fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64() * 1000.
    }

    /// One look that does not move, for interface animations turned off.
    pub(super) fn still(&mut self, stage: Area, phone: Area) -> Vec<Mark> {
        self.frame(stage, phone, 0.);
        self.frame(stage, phone, 1000.)
    }

    pub(super) fn new(feature: PromoFeature, seed: u64) -> Self {
        let set = set_of(feature);
        let kind = match set {
            Set::Matrix => Kind::Matrix(Vec::new()),
            Set::SpeedLines => Kind::Lines {
                items: vec![Drifting::default(); LINES],
                pace: 1.,
            },
            Set::Hello => Kind::Hello(vec![Word::default(); WORDS]),
            _ => {
                let sprites = sprites(set);
                let around = set == Set::Stars;
                Kind::Drift {
                    sprites,
                    items: vec![Drifting::default(); if around { STARS } else { ICONS }],
                    orbit: vec![0.; sprites.len()],
                    orbits: around || set == Set::Formatting,
                    around,
                }
            }
        };
        Self {
            feature,
            kind,
            stage: Area::default(),
            phone: Area::default(),
            random: Random::seeded(seed),
            last: 0.,
            clock: Instant::now(),
        }
    }

    /// The box sparkles are born round: `.4` of the phone's width each way.
    fn drift_field(stage: Area, phone: Area, around: bool) -> Area {
        if !around {
            return stage.inset(30., 30.);
        }
        let half = (phone.w * 0.4).round();
        let (x, y) = phone.center();
        Area {
            x: x - half,
            y: y - half,
            w: half * 2.,
            h: half * 2.,
        }
    }

    fn drifting(
        random: &mut Random,
        sprites: &[Sprite],
        field: Area,
        around: bool,
        taken: &[Drifting],
        now: f64,
    ) -> Drifting {
        let sprite = random.index(sprites.len());
        let look = sprites.get(sprite);
        let center = field.center();
        let at = if around {
            let radius = random.unit() * field.w;
            let angle = random.unit() * TAU;
            (
                center.0 + radius * angle.sin(),
                center.1 + radius * angle.cos(),
            )
        } else {
            farthest(
                random,
                |at| {
                    taken
                        .iter()
                        .map(|other| squared(other.at, at))
                        .fold(f32::MAX, f32::min)
                },
                |random| field.random(random),
            )
        };
        Drifting {
            sprite,
            at,
            toward: direction(center, at),
            turn: if look.is_some_and(|look| look.turned) {
                (random.unit() * 2. - 1.) * PI / 4.
            } else {
                0.
            },
            alpha: (0.5 + 0.5 * random.unit()) * look.map_or(0., |look| look.ink * look.most),
            born: now,
            dies: now + 2000. + random.index(1000) as f64,
        }
    }

    fn lines_field(stage: Area) -> Area {
        let mut field = stage.inset(100., 100.);
        field.y += stage.h * 0.1;
        field
    }

    fn line(random: &mut Random, stage: Area, anywhere: bool, now: f64) -> Drifting {
        let field = Self::lines_field(stage);
        let at = if anywhere { stage } else { field }.random(random);
        Drifting {
            at,
            toward: direction(field.center(), at),
            dies: now + 2000. + random.index(1000) as f64,
            ..Drifting::default()
        }
    }

    fn word(
        random: &mut Random,
        index: usize,
        stage: Area,
        taken: &[Word],
        now: f64,
        first: bool,
    ) -> Word {
        let text = HELLO
            .get(random.index(HELLO.len()))
            .copied()
            .unwrap_or("Hello");
        let length = text.chars().count();
        let scale = (0.6 + 0.45 * random.unit())
            * match length {
                8.. => 0.6,
                6..=7 => 0.75,
                _ => 1.,
            };
        let field = stage.inset(0., stage.h * 0.1);
        let width = word_width(text);
        let middle = field.center().0;
        let (left, right) = if index.is_multiple_of(2) {
            (field.x + width / 4., middle - width / 2.)
        } else {
            (middle + width / 2., field.x + field.w - width / 4.)
        };
        let side = Area {
            x: left,
            w: (right - left).max(1.),
            ..field
        };
        let at = farthest(
            random,
            |at| {
                taken
                    .iter()
                    .filter(|other| !other.text.is_empty())
                    .map(|other| {
                        let across = word_width(other.text) * other.scale * 1.1;
                        let dx = (other.at.0 + across - at.0)
                            .abs()
                            .min((other.at.0 - at.0).abs());
                        dx * dx + (other.at.1 - at.1).powi(2)
                    })
                    .fold(f32::MAX, f32::min)
            },
            |random| side.random(random),
        );
        let lasts = 2250. + random.index(2250) as f64;
        Word {
            text,
            at,
            scale,
            alpha: 0.5 + 0.5 * random.unit(),
            born: now
                - if first {
                    f64::from(random.unit()) * 0.9 * lasts
                } else {
                    0.
                },
            lasts,
        }
    }

    fn drop(random: &mut Random, now: f64) -> Drop {
        Drop {
            y: 0,
            length: 4 + random.index(6),
            stepped: now,
        }
    }

    /// The stage or the phone in it changed: everything is born anew.
    fn place(&mut self, stage: Area, phone: Area, now: f64) {
        self.stage = stage;
        self.phone = phone;
        let random = &mut self.random;
        match &mut self.kind {
            Kind::Drift {
                sprites,
                items,
                around,
                ..
            } => {
                let field = Self::drift_field(stage, phone, *around);
                let count = items.len();
                let mut born = Vec::with_capacity(count);
                for _ in 0..count {
                    let item = Self::drifting(random, sprites, field, *around, &born, now);
                    born.push(item);
                }
                *items = born;
            }
            Kind::Lines { items, .. } => {
                for item in items {
                    *item = Self::line(random, stage, true, now);
                }
            }
            Kind::Hello(words) => {
                let mut born = Vec::with_capacity(words.len());
                for index in 0..words.len() {
                    let word = Self::word(random, index, stage, &born, now, true);
                    born.push(word);
                }
                *words = born;
            }
            Kind::Matrix(columns) => {
                let across = (stage.w / CELL) as usize;
                let down = (stage.h / CELL) as usize;
                *columns = (0..=across)
                    .map(|_| {
                        let mut drop = Self::drop(random, now);
                        drop.y = random.index(down);
                        Column {
                            drops: vec![drop],
                            digits: (0..=down)
                                .map(|_| Digit {
                                    shown: random.index(16),
                                    next: random.index(16),
                                    next_at: now + 150. + random.index(300) as f64,
                                })
                                .collect(),
                        }
                    })
                    .collect();
            }
        }
    }

    /// `setVideoProgress`: the lines rush in the middle of the clip and
    /// all but stop at its ends.
    pub(super) fn set_progress(&mut self, progress: f32) {
        if let Kind::Lines { pace, .. } = &mut self.kind {
            let progress = progress.clamp(0., 1.);
            let edge = (progress.min(1. - progress) * 9.).min(1.);
            *pace = 0.02 + 0.98 * edge;
        }
    }

    /// The marks at `now` (milliseconds); moves everything on.
    pub(super) fn frame(&mut self, stage: Area, phone: Area, now: f64) -> Vec<Mark> {
        if stage.w <= 0. || stage.h <= 0. {
            return Vec::new();
        }
        if self.stage != stage || self.phone != phone {
            self.place(stage, phone, now);
        }
        // The clock standing still moves nothing (`still`).
        let delta = if now > self.last {
            (now - self.last).clamp(4., 50.) as f32
        } else {
            0.
        };
        self.last = self.last.max(now);
        let random = &mut self.random;
        let mut marks = Vec::new();
        match &mut self.kind {
            Kind::Drift {
                sprites,
                items,
                orbit,
                orbits,
                around,
            } => {
                let field = Self::drift_field(stage, phone, *around);
                let center = field.center();
                let hidden = phone.inset(10., 10.);
                if *orbits {
                    for (index, angle) in orbit.iter_mut().enumerate() {
                        *angle += TAU * delta / (40_000. + 10_000. * index as f32);
                    }
                }
                for index in 0..items.len() {
                    let Some(item) = items.get_mut(index) else {
                        continue;
                    };
                    let angle = orbit.get(item.sprite).copied().unwrap_or(0.);
                    let (dx, dy) = (item.at.0 - center.0, item.at.1 - center.1);
                    let at = (
                        center.0 + dx * angle.cos() - dy * angle.sin(),
                        center.1 + dx * angle.sin() + dy * angle.cos(),
                    );
                    if let Some(look) = sprites.get(item.sprite)
                        && !hidden.contains(at)
                    {
                        let left = (item.dies - now) as f32;
                        let fade = if left < 200. {
                            (left / 150.).clamp(0., 1.)
                        } else {
                            1.
                        };
                        let shown = ((now - item.born) as f32 / 200.).clamp(0., 1.);
                        marks.push(Mark::Icon {
                            path: look.path,
                            side: look.side,
                            at,
                            scale: overshoot(shown),
                            turn: item.turn,
                            alpha: item.alpha * fade,
                        });
                    }
                    item.at.0 += item.toward.0 * DRIFT * delta;
                    item.at.1 += item.toward.1 * DRIFT * delta;
                    if now > item.dies || (*around && !stage.contains(at)) {
                        let around = *around;
                        let born = Self::drifting(random, sprites, field, around, items, now);
                        if let Some(item) = items.get_mut(index) {
                            *item = born;
                        }
                    }
                }
            }
            Kind::Lines { items, pace } => {
                let step = LINE_SPEED * delta * *pace;
                for item in items {
                    let (dx, dy) = item.toward;
                    marks.push(Mark::Line {
                        from: item.at,
                        to: (item.at.0 + 30. * dx, item.at.1 + 30. * dy),
                    });
                    item.at = (item.at.0 + dx * step, item.at.1 + dy * step);
                    if now > item.dies || !stage.contains(item.at) {
                        *item = Self::line(random, stage, false, now);
                    }
                }
            }
            Kind::Hello(words) => {
                for index in 0..words.len() {
                    let Some(word) = words.get(index).copied() else {
                        continue;
                    };
                    let progress = ((now - word.born) / word.lasts).clamp(0., 1.) as f32;
                    let wave = 1. - 4. * (progress - 0.5).powi(2);
                    marks.push(Mark::Text {
                        text: word.text.into(),
                        size: HELLO_FONT,
                        at: word.at,
                        scale: word.scale * (0.7 + 0.4 * wave),
                        alpha: word.alpha * wave,
                    });
                    if progress >= 1. {
                        let born = Self::word(random, index, stage, words, now, false);
                        if let Some(word) = words.get_mut(index) {
                            *word = born;
                        }
                    }
                }
            }
            Kind::Matrix(columns) => {
                let hidden = phone.inset(CELL, CELL);
                for (x, column) in columns.iter_mut().enumerate() {
                    column.fall(random, now);
                    let Column { drops, digits } = column;
                    for drop in drops {
                        let top = drop.y.saturating_sub(drop.length);
                        for (y, digit) in digits.iter_mut().enumerate().take(drop.y).skip(top) {
                            let at = (CELL * x as f32, CELL * y as f32);
                            if hidden.contains(at) {
                                continue;
                            }
                            let behind = (drop.y - y) as f32 / (drop.length - 1) as f32;
                            let alpha = (0.2 + 0.8 * (1. - behind)).clamp(0., 1.);
                            digit.marks(random, at, alpha * 30. / 255., now, &mut marks);
                        }
                    }
                }
            }
        }
        marks
    }
}

impl Column {
    /// One step down every 50 ms; a drop past the bottom starts over.
    fn fall(&mut self, random: &mut Random, now: f64) {
        let down = self.digits.len().saturating_sub(1);
        let mut spawn = false;
        let count = self.drops.len();
        for (index, drop) in self.drops.iter_mut().enumerate() {
            if now - drop.stepped <= 50. {
                continue;
            }
            drop.y += 1;
            drop.stepped = now;
            spawn |= index + 1 == count && drop.y > drop.length && random.index(4) == 0;
        }
        self.drops.retain(|drop| drop.y < down + drop.length);
        if spawn || self.drops.is_empty() {
            self.drops.push(PromoParticles::drop(random, now));
        }
    }
}

impl Digit {
    fn marks(
        &mut self,
        random: &mut Random,
        (x, y): (f32, f32),
        alpha: f32,
        now: f64,
        marks: &mut Vec<Mark>,
    ) {
        let left = (self.next_at - now) as f32;
        let turned = (1. - left / 150.).clamp(0., 1.);
        let mut push = |digit: usize, alpha: f32| {
            if alpha > 0. {
                marks.push(Mark::Text {
                    text: format!("{digit:X}").into(),
                    size: CELL,
                    at: (x + CELL / 2., y + CELL / 2.),
                    scale: 1.,
                    alpha,
                });
            }
        };
        push(self.shown, alpha * (1. - turned));
        push(self.next, alpha * turned);
        if turned >= 1. {
            self.shown = self.next;
            self.next = random.index(16);
            self.next_at = now + 150. + random.index(300) as f64;
        }
    }
}

/// About how wide a greeting is: only spaces the words apart.
fn word_width(text: &str) -> f32 {
    text.chars().count() as f32 * HELLO_FONT * 0.6
}

/// `at` moved, turned and scaled round its centre in scaled pixels.
fn posed(center: Point<Pixels>, scale: f32, turn: f32, window: &Window) -> TransformationMatrix {
    let by = window.scale_factor();
    let center = point(center.x.scale(by), center.y.scale(by));
    TransformationMatrix::unit()
        .translate(center)
        .rotate(radians(turn))
        .scale(size(scale, scale))
}

/// Paints `marks` in white from the stage's corner `origin`.
pub(super) fn paint_marks(
    marks: Vec<Mark>,
    origin: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let on_stage = |(x, y): (f32, f32)| point(origin.x + px(x), origin.y + px(y));
    let mut lines = PathBuilder::stroke(px(1.));
    let mut any = false;
    for mark in marks {
        match mark {
            Mark::Icon {
                path,
                side,
                at,
                scale,
                turn,
                alpha,
            } => {
                // Laid out round the zero point: the matrix alone moves it,
                // so it drifts between whole pixels.
                let half = px(side / 2.);
                let bounds = Bounds::new(point(-half, -half), size(px(side), px(side)));
                let pose = posed(on_stage(at), scale, turn, window);
                let ink = white().opacity(alpha);
                if let Err(error) = window.paint_svg(bounds, path.into(), None, pose, ink, cx) {
                    log::debug!("premium particle: {error}");
                }
            }
            Mark::Line { from, to } => {
                lines.move_to(on_stage(from));
                lines.line_to(on_stage(to));
                any = true;
            }
            Mark::Text {
                text,
                size: font_size,
                at,
                scale,
                alpha,
            } => {
                let mut font = window.text_style().font();
                font.weight = FontWeight::BOLD;
                let run = TextRun {
                    len: text.len(),
                    font,
                    color: white().opacity(alpha),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line = window
                    .text_system()
                    .shape_line(text, px(font_size), &[run], None);
                let height = px(font_size * 1.25);
                let corner = point(-line.width() / 2., -height / 2.);
                let pose = posed(on_stage(at), scale, 0., window);
                window.with_sprite_transformation(pose, |window| {
                    if let Err(error) =
                        line.paint(corner, height, TextAlign::Left, None, window, cx)
                    {
                        log::debug!("premium greeting: {error}");
                    }
                });
            }
        }
    }
    if any && let Ok(lines) = lines.build() {
        window.paint_path(lines, white().opacity(80. / 255.));
    }
}

#[cfg(test)]
mod tests {
    use super::{Area, Kind, Mark, PromoParticles};
    use qiro::premium_hub::PremiumFeature;

    const STAGE: Area = Area {
        x: 0.,
        y: 0.,
        w: 392.,
        h: 312.,
    };
    const PHONE: Area = Area {
        x: 105.,
        y: 60.,
        w: 182.,
        h: 252.,
    };

    /// Ten seconds of every set: no particle is lost, none is drawn over
    /// the clip, and the opacity stays one.
    #[test]
    fn every_set_keeps_its_particles_off_the_clip() {
        for feature in PremiumFeature::ALL {
            let mut field = PromoParticles::new(feature.into(), 7);
            field.set_progress(0.5);
            let mut drawn = 0;
            for frame in 0..600 {
                for mark in field.frame(STAGE, PHONE, f64::from(frame) * 16.7) {
                    drawn += 1;
                    if let Mark::Icon { at, alpha, .. } = mark {
                        assert!(!PHONE.inset(10., 10.).contains(at), "{feature:?}");
                        assert!((0. ..=1.).contains(&alpha), "{feature:?}");
                    }
                }
            }
            assert!(drawn > 600, "{feature:?} drew {drawn}");
        }
    }

    #[test]
    fn the_speed_lines_wait_at_the_ends_of_the_clip() {
        let mut field = PromoParticles::new(PremiumFeature::ImprovedDownloadSpeed.into(), 1);
        let pace = |field: &PromoParticles| match &field.kind {
            Kind::Lines { pace, .. } => *pace,
            _ => 0.,
        };
        field.set_progress(0.);
        assert!((pace(&field) - 0.02).abs() < 0.001);
        field.set_progress(0.5);
        assert!((pace(&field) - 1.).abs() < 0.001);
        field.set_progress(1.);
        assert!((pace(&field) - 0.02).abs() < 0.001);
    }
}
