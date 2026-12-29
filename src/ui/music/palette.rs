//! The player's colours: the cover of what plays or of the page, blurred into
//! the background and read for the accent, so the player always goes with it.
use super::aura::Life;
use super::*;
use crate::ui::appearance::accent_rgb_from;
use crate::ui::motion::{Glide, linear};
use gpui_kit::component::{ActiveTheme as _, Theme};
use image::{RgbImage, RgbaImage, imageops};
use qiro::theme_colorize::{Hsl, Hsv, WCAG_AA, contrast, readable};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Under the lyrics beside a chat, before the cover is read.
const LYRICS_BASE: Hsla = Hsla {
    h: 0.,
    s: 0.,
    l: 0.09,
    a: 1.,
};
/// One track's colours turn into the next one's this long.
const TURN: Duration = Duration::from_millis(600);
/// The hue circle in this many parts.
const PARTS: usize = 12;
/// A cover is read at this size, and blurred at the other.
const SIDE: u32 = 32;
const BLURRED: u32 = 96;
/// The side it is drawn from: stretched over a full screen from fewer
/// pixels, its steps of colour show as squares.
const SHOWN: u32 = 256;
/// Read covers kept; the ones on screen stay whatever happens.
const KEPT: usize = 64;

/// What a cover gives the player.
#[derive(Clone)]
pub(super) struct Cover {
    /// 0xRRGGBB.
    accent: u32,
    /// The cover itself, blurred until only its colours are left.
    picture: Arc<RenderImage>,
}

enum Tint {
    Loading {
        _task: Task<()>,
    },
    /// `None` for a file that is no picture.
    Ready(Option<Cover>),
}

/// The accent, and the picture behind everything while there is a cover.
#[derive(Clone, Default)]
struct Ground {
    accent: u32,
    picture: Option<Arc<RenderImage>>,
}

impl PartialEq for Ground {
    fn eq(&self, other: &Self) -> bool {
        self.accent == other.accent
            && self.picture.as_ref().map(|p| p.id) == other.picture.as_ref().map(|p| p.id)
    }
}

pub(super) struct Tints {
    read: HashMap<PathBuf, Tint>,
    from: Ground,
    /// `None` until the first colours are known.
    to: Option<Ground>,
    turn: Glide,
    /// The theme in the colours of now, and what it was made of.
    look: Option<(Made, Rc<Theme>)>,
    /// The background's life, and its last frame.
    life: Life,
    stepped: Instant,
}

/// Everything a tinted theme depends on.
#[derive(Clone, Copy, PartialEq)]
struct Made {
    accent: u32,
    background: Hsla,
    foreground: Hsla,
}

impl Default for Tints {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            read: HashMap::new(),
            from: Ground::default(),
            to: None,
            turn: Glide::settled(1., now, linear),
            look: None,
            life: Life::default(),
            stepped: now,
        }
    }
}

impl Tints {
    fn accent(&self, now: Instant) -> u32 {
        let to = self.to.as_ref().map_or(0, |to| to.accent);
        blend(self.from.accent, to, self.turn.value(now))
    }

    /// Head for `to`; true while on the way. A turn under way ends first, so
    /// quick skips never jump.
    fn head_for(&mut self, to: Ground, animate: bool, now: Instant) -> bool {
        let turning = self.turn.animating(now);
        if !turning && self.to.as_ref() != Some(&to) {
            // The first colours are there at once.
            let from = self.to.replace(to);
            self.turn = Glide::settled(0., now, linear);
            self.turn.go(1., TURN, animate && from.is_some(), now);
            self.from = from.unwrap_or_default();
            self.forget_old();
        }
        self.turn.animating(now)
    }

    /// Let go of covers nobody looks at once there are too many.
    fn forget_old(&mut self) {
        if self.read.len() <= KEPT {
            return;
        }
        let on_screen = [Some(&self.from), self.to.as_ref()].map(|ground| {
            ground
                .and_then(|ground| ground.picture.as_ref())
                .map(|picture| picture.id)
        });
        let mut old = Vec::new();
        self.read.retain(|_, tint| match tint {
            Tint::Ready(Some(cover)) if !on_screen.contains(&Some(cover.picture.id)) => {
                old.push(cover.picture.clone());
                false
            }
            _ => true,
        });
        crate::ui::image_budget::retire_all(old);
    }

    /// The background a frame later: it wanders at `pace`, 0 to stand still,
    /// and swells with `beat` quicker than it settles.
    fn live(&mut self, pace: f32, beat: f32, now: Instant) {
        let passed = now
            .saturating_duration_since(self.stepped)
            .as_secs_f32()
            .min(0.1);
        self.stepped = now;
        let follow = if beat > self.life.beat { 20. } else { 5. };
        self.life.beat += (beat - self.life.beat) * (passed * follow).min(1.);
        self.life.drift += passed * pace * (1. + self.life.beat);
    }
}

/// `a` turned into `b` by `t`.
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let part = |shift: u32| {
        let (a, b) = (((a >> shift) & 0xff) as f32, ((b >> shift) & 0xff) as f32);
        ((a + (b - a) * t.clamp(0., 1.)).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}

/// `color` with its saturation and lightness brought into range.
fn toned(color: u32, saturation: (f64, f64), lightness: (f64, f64)) -> Hsla {
    let mut hsl = Hsl::of(color);
    // A grey cover keeps the player grey.
    if hsl.saturation > 0.05 {
        hsl.saturation = hsl.saturation.clamp(saturation.0, saturation.1);
    }
    hsl.lightness = hsl.lightness.clamp(lightness.0, lightness.1);
    rgb(hsl.to_rgb()).into()
}

/// The colour of a picture: its strongest hue, or a grey for a grey one.
fn accent_of(picture: &RgbImage) -> u32 {
    #[derive(Clone, Copy, Default)]
    struct Part {
        weight: f64,
        sum: [f64; 3],
    }
    let mut parts = [Part::default(); PARTS];
    let (mut saturation, mut value) = (0., 0.);
    for pixel in picture.pixels() {
        let [r, g, b] = pixel.0;
        let hsv = Hsv::of(u32::from_be_bytes([0, r, g, b]));
        let (s, v) = (
            f64::from(hsv.saturation) / 255.,
            f64::from(hsv.value) / 255.,
        );
        saturation += s;
        value += v;
        if hsv.hue < 0 || v < 0.12 {
            continue;
        }
        let weight = (0.05 + s * s) * (0.3 + v);
        if let Some(part) = parts.get_mut(hsv.hue as usize * PARTS / 360) {
            part.weight += weight;
            for (sum, channel) in part.sum.iter_mut().zip([r, g, b]) {
                *sum += f64::from(channel) * weight;
            }
        }
    }
    let pixels = f64::from((picture.width() * picture.height()).max(1));
    let best = parts
        .into_iter()
        .max_by(|a, b| a.weight.total_cmp(&b.weight))
        .filter(|best| best.weight > 0. && saturation / pixels >= 0.16);
    match best {
        Some(best) => best.sum.iter().fold(0, |rgb, sum| {
            (rgb << 8) | (sum / best.weight).round().clamp(0., 255.) as u32
        }),
        None => {
            let grey = ((value / pixels).clamp(0.3, 0.5) * 255.).round() as u32;
            (grey << 16) | (grey << 8) | grey
        }
    }
}

/// `small` with nothing left of it but its colours.
fn blurred(small: &RgbaImage) -> Arc<RenderImage> {
    let large = imageops::resize(small, BLURRED, BLURRED, imageops::FilterType::Triangle);
    let soft = imageops::blur(&large, 7.);
    let mut blurred = imageops::resize(&soft, SHOWN, SHOWN, imageops::FilterType::CatmullRom);
    for pixel in blurred.pixels_mut() {
        pixel.0.swap(0, 2);
        pixel.0[3] = 255;
    }
    Arc::new(RenderImage::new(smallvec::SmallVec::from_buf([
        image::Frame::new(blurred),
    ])))
}

fn read(path: &Path) -> Option<Cover> {
    // A FIFO or device would block the read forever.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    // A decoder's panic on a broken file costs only the colours.
    qiro_panic_guard::guarded(|| {
        let picture = image::ImageReader::open(path)
            .ok()?
            .with_guessed_format()
            .ok()?
            .decode()
            .ok()?;
        let small = picture.thumbnail_exact(SIDE, SIDE);
        Some(Cover {
            accent: accent_of(&small.to_rgb8()),
            picture: blurred(&small.to_rgba8()),
        })
    })
    .ok()
    .flatten()
}

/// The theme with the cover's accent, and surfaces the background shines
/// through.
fn tinted(base: &Theme, accent: u32) -> Theme {
    let dark = base.is_dark();
    let first: Hsla = rgb(accent).into();
    let vivid = if dark {
        toned(accent, (0.4, 0.92), (0.7, 0.8))
    } else {
        toned(accent, (0.4, 0.92), (0.36, 0.48))
    };
    // Read over the picture, not only over the theme's own ground.
    let ground = base.background.blend(first.opacity(0.4));
    let accent = readable(accent_rgb_from(vivid), accent_rgb_from(ground), 3.);
    let accent = readable(accent, accent_rgb_from(base.background), WCAG_AA);
    let ink = if contrast(0xff_ffff, accent) >= 3. {
        gpui_kit::white()
    } else {
        gpui_kit::black().opacity(0.88)
    };
    let mut theme = base.clone();
    let fg = theme.foreground;
    let accent: Hsla = rgb(accent).into();
    theme.primary = accent;
    theme.primary_hover = accent.blend(ink.opacity(0.12));
    theme.primary_foreground = ink;
    theme.ring = accent;
    theme.muted_foreground = fg.opacity(if dark { 0.78 } else { 0.74 });
    theme.popover = if dark {
        gpui_kit::black().opacity(0.24)
    } else {
        gpui_kit::white().opacity(0.6)
    };
    theme.secondary = fg.opacity(if dark { 0.13 } else { 0.08 });
    theme.secondary_hover = fg.opacity(if dark { 0.2 } else { 0.13 });
    theme
}

impl QiroApp {
    /// What the picture at `path` gives; the outer `None` while it is being
    /// read, the inner for a file that is no picture.
    fn cover_palette(&mut self, path: &Path, cx: &mut Context<Self>) -> Option<Option<Cover>> {
        match self.music.tints.read.get(path) {
            Some(Tint::Ready(cover)) => return Some(cover.clone()),
            Some(Tint::Loading { .. }) => return None,
            None => {}
        }
        let key = path.to_path_buf();
        // screen-scope: a cover belongs to no account, and the music outlives
        // the screen.
        let task = Self::spawn_app(cx, async move |this, cx| {
            let asked = key.clone();
            let cover = cx.background_spawn(async move { read(&asked) }).await;
            this.update(cx, |this, cx| {
                this.music.tints.read.insert(key, Tint::Ready(cover));
                cx.notify();
            })
            .ok();
        });
        self.music
            .tints
            .read
            .insert(path.to_path_buf(), Tint::Loading { _task: task });
        None
    }

    /// The picture the page takes its colours from: its own, or the one of
    /// what plays, or the first of the home page. A closed player has only
    /// the song. `Err` while it is on its way, `Ok(None)` when there is none.
    fn tint_cover(
        &mut self,
        playing: Option<&now::Playing>,
        cx: &mut Context<Self>,
    ) -> Result<Option<PathBuf>, ()> {
        let own = match &self.music.place.page {
            _ if !self.music.is_open() => None,
            Page::Album(album) => Some(album.artwork.clone()),
            Page::Track(track) => Some(track.artwork.clone()),
            Page::Artist(artist) => Some(artist.avatar.clone()),
            Page::Playlist(id) => self
                .music
                .library
                .playlist(id)
                .and_then(|list| list.tracks.first())
                .map(|track| track.artwork.clone()),
            Page::Tab(_) | Page::Shelf(_) => None,
        };
        let art = match (own, playing) {
            (Some(art), _) => art,
            (None, Some(playing)) => match (&playing.cover, &playing.track) {
                (Some(cover), _) => return Ok(Some(cover.clone())),
                (None, Some(track)) => track.artwork.clone(),
                (None, None) => return Ok(None),
            },
            (None, None) => self
                .music
                .home
                .ready()
                .and_then(|home| home.trending.first())
                .map(|track| track.artwork.clone())
                .unwrap_or_default(),
        };
        if art.is_empty() {
            return Ok(None);
        }
        let art = qiro::soundcloud::sized_artwork(&art, "t200x200");
        match self.music_cover(&art, cx) {
            Some(path) => Ok(Some(path)),
            None if self.music.covers.is_missing(&art) => Ok(None),
            None => Err(()),
        }
    }

    /// Bring the player's colours up to this frame; true while they change.
    pub(in crate::ui) fn follow_music_colors(
        &mut self,
        playing: Option<&now::Playing>,
        animate: bool,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> bool {
        let cover = match self.tint_cover(playing, cx) {
            Ok(Some(path)) => self.cover_palette(&path, cx),
            Ok(None) => Some(None),
            Err(()) => None,
        };
        let plain = Ground {
            accent: accent_rgb_from(cx.theme().primary),
            picture: None,
        };
        let to = match (cover, &self.music.tints.to) {
            (Some(Some(cover)), _) => Ground {
                accent: cover.accent,
                picture: Some(cover.picture),
            },
            (Some(None), _) | (None, None) => plain,
            // The old colours stay until the new cover is read.
            (None, Some(to)) => to.clone(),
        };
        let moving = self.music.tints.head_for(to, animate, now);
        let theme = cx.theme();
        let made = Made {
            accent: self.music.tints.accent(now),
            background: theme.background,
            foreground: theme.foreground,
        };
        if self.music.tints.look.as_ref().map(|look| look.0) != Some(made) {
            let look = Rc::new(tinted(theme, made.accent));
            self.music.tints.look = Some((made, look));
        }
        moving
    }

    /// Move the background on by a frame, and ask for the next: with the
    /// song's beat while it plays, slowly without it.
    pub(in crate::ui) fn live_music(&mut self, now: Instant, cx: &mut Context<Self>) {
        let animate = crate::ui::surface_reveal::animate(cx);
        let playing = self.is_playing();
        let (pace, beat) = match (animate, playing) {
            (true, true) => (1., self.players.audio.beat()),
            (true, false) => (0.4, 0.),
            (false, _) => (0., 0.),
        };
        self.music.tints.live(pace, beat, now);
        if animate {
            self.request_app_tick(if playing { 30 } else { 20 }, cx);
        }
    }

    /// The one background of the player: the cover's own colours, wandering,
    /// under the theme's.
    pub(super) fn music_backdrop(&self, cx: &App) -> Div {
        let theme = cx.theme();
        let shade = theme
            .background
            .opacity(if theme.is_dark() { 0.68 } else { 0.82 });
        self.backdrop(theme.background, shade, theme.is_dark())
    }

    /// The ground of the lyrics beside a chat, dark enough for white words in
    /// either theme; its parent clips it.
    pub(in crate::ui) fn lyrics_ground(&self) -> Div {
        self.backdrop(LYRICS_BASE, gpui_kit::black().opacity(0.6), true)
    }

    fn backdrop(&self, base: Hsla, shade: Hsla, dark: bool) -> Div {
        let tints = &self.music.tints;
        let t = tints.turn.value(Instant::now());
        // The new picture comes over the old one, or the old one goes.
        let (from, to) = (
            tints.from.picture.as_ref(),
            tints.to.as_ref().and_then(|to| to.picture.as_ref()),
        );
        let old = from.filter(|_| t < 1.).map(|picture| {
            let shown = if to.is_some() { 1. } else { 1. - t };
            super::aura::picture(picture, tints.life).opacity(shown)
        });
        let new = to.map(|picture| super::aura::picture(picture, tints.life).opacity(t));
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(base)
            .children(old)
            .children(new)
            .child(div().absolute().inset_0().bg(shade))
            .children(
                self.music_glow(if dark { 0.24 } else { 0.08 })
                    .map(|glow| super::aura::glow(glow, tints.life)),
            )
    }

    /// The accent as light of `strength`, half as strong again on the beat;
    /// `None` without a cover.
    pub(super) fn music_glow(&self, strength: f32) -> Option<Hsla> {
        let tints = &self.music.tints;
        tints.to.as_ref()?.picture.as_ref()?;
        let accent: Hsla = rgb(tints.accent(Instant::now())).into();
        let beat = tints.life.beat;
        Some(accent.opacity(strength * (1. + 0.5 * beat)))
    }

    /// The theme in the player's colours.
    pub(in crate::ui) fn music_theme(&self, cx: &App) -> Rc<Theme> {
        match &self.music.tints.look {
            Some((_, look)) => look.clone(),
            None => Rc::new(cx.theme().clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::{Ground, Tints, accent_of, blurred};
    use std::time::{Duration, Instant};

    #[test]
    fn a_covers_strongest_hue_is_its_accent() {
        let picture = image::RgbImage::from_fn(10, 10, |x, _| {
            image::Rgb(if x < 7 { [200, 30, 30] } else { [30, 30, 200] })
        });
        assert_eq!(accent_of(&picture), 0xc81e1e);
    }

    #[test]
    fn a_grey_cover_stays_grey() {
        let picture = image::RgbImage::from_pixel(10, 10, image::Rgb([92, 90, 90]));
        assert_eq!(accent_of(&picture), 0x5c5c5c);
    }

    #[test]
    fn the_background_has_the_covers_own_colour() {
        let picture = image::RgbaImage::from_pixel(32, 32, image::Rgba([200, 30, 60, 255]));
        let picture = blurred(&picture);
        // BGRA, as the window takes it.
        assert_eq!(
            picture.as_bytes(0).and_then(|bytes| bytes.first_chunk()),
            Some(&[60, 30, 200, 255])
        );
    }

    #[test]
    fn a_turn_ends_before_the_next_one_starts() {
        let ground = |accent| Ground {
            accent,
            picture: None,
        };
        let (mut tints, start) = (Tints::default(), Instant::now());
        assert!(!tints.head_for(ground(0xff0000), true, start));
        assert!(tints.head_for(ground(0x00ff00), true, start));
        let half = start + Duration::from_millis(300);
        let before = tints.accent(half);
        assert!(tints.head_for(ground(0x0000ff), true, half));
        assert_eq!(tints.accent(half), before);
        let done = start + Duration::from_millis(700);
        assert!(tints.head_for(ground(0x0000ff), true, done));
        assert_eq!(tints.accent(done), 0x00ff00);
    }
}
