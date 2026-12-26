//! The player's colours: read from the cover of what plays or of the page,
//! and laid over the theme, so the whole player changes with the music.
use super::*;
use crate::ui::appearance::accent_rgb_from;
use crate::ui::motion::{Glide, linear};
use gpui_kit::component::{ActiveTheme as _, Theme};
use image::RgbImage;
use qiro::theme_colorize::{Hsl, Hsv, WCAG_AA, contrast, readable};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Four colours (0xRRGGBB), the cover's strongest first.
pub(in crate::ui) type Palette = [u32; 4];

/// One track's colours turn into the next one's this long.
const TURN: Duration = Duration::from_millis(600);
/// The hue circle in this many parts.
const PARTS: usize = 24;
/// A cover is read at this size.
const SIDE: u32 = 48;

/// A cover's colours; `None` inside for a grey cover.
enum Tint {
    Loading { _task: Task<()> },
    Ready(Option<Palette>),
}

pub(super) struct Tints {
    read: HashMap<PathBuf, Tint>,
    from: Palette,
    to: Palette,
    turn: Glide,
    /// The theme in the colours of now, and what it was made of.
    look: Option<(Made, Rc<Theme>)>,
    /// How far the background has drifted, in seconds, and its last frame.
    drift: f32,
    stepped: Instant,
}

/// Everything a tinted theme depends on.
#[derive(Clone, Copy, PartialEq)]
struct Made {
    colors: Palette,
    background: Hsla,
    foreground: Hsla,
}

impl Default for Tints {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            read: HashMap::new(),
            from: Palette::default(),
            to: Palette::default(),
            turn: Glide::settled(1., now, linear),
            look: None,
            drift: 0.,
            stepped: now,
        }
    }
}

impl Tints {
    pub(super) fn colors(&self, now: Instant) -> Palette {
        let t = self.turn.value(now);
        let mut colors = self.to;
        for (color, from) in colors.iter_mut().zip(self.from) {
            *color = blend(from, *color, t);
        }
        colors
    }

    /// Head for `to`; true while on the way.
    fn head_for(&mut self, to: Palette, animate: bool, now: Instant) -> bool {
        if self.to != to {
            // The first colours are there at once.
            let first = self.to == Palette::default();
            self.from = self.colors(now);
            self.to = to;
            self.turn = Glide::settled(0., now, linear);
            self.turn.go(1., TURN, animate && !first, now);
        }
        self.turn.animating(now)
    }

    /// The background's clock: it runs only while `moving`.
    pub(super) fn drift(&mut self, moving: bool, now: Instant) -> f32 {
        let passed = now.saturating_duration_since(self.stepped).as_secs_f32();
        self.stepped = now;
        if moving {
            self.drift += passed.min(0.1);
        }
        self.drift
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

/// `color` with its hue turned by `degrees`.
fn turned(color: u32, degrees: f64) -> u32 {
    let mut hsl = Hsl::of(color);
    if hsl.hue >= 0. {
        hsl.hue = (hsl.hue + degrees).rem_euclid(360.);
    }
    hsl.to_rgb()
}

/// `color` with its saturation and lightness brought into range.
fn toned(color: u32, saturation: (f64, f64), lightness: (f64, f64)) -> Hsla {
    let mut hsl = Hsl::of(color);
    hsl.saturation = hsl.saturation.clamp(saturation.0, saturation.1);
    hsl.lightness = hsl.lightness.clamp(lightness.0, lightness.1);
    rgb(hsl.to_rgb()).into()
}

/// The colours around one accent, where there is no cover to read.
fn around(accent: u32) -> Palette {
    [
        accent,
        turned(accent, 45.),
        turned(accent, -40.),
        turned(accent, 85.),
    ]
}

/// The four strongest hues of a picture; `None` when it is grey.
pub(super) fn palette_of(picture: &RgbImage) -> Option<Palette> {
    #[derive(Clone, Copy, Default)]
    struct Part {
        weight: f64,
        sum: [f64; 3],
    }
    let mut parts = [Part::default(); PARTS];
    let mut whole = 0.;
    for pixel in picture.pixels() {
        let [r, g, b] = pixel.0;
        let hsv = Hsv::of(u32::from_be_bytes([0, r, g, b]));
        if hsv.hue < 0 || hsv.saturation < 40 || hsv.value < 36 {
            continue;
        }
        let weight = f64::from(hsv.saturation) * f64::from(hsv.value) / (255. * 255.);
        if let Some(part) = parts.get_mut(hsv.hue as usize * PARTS / 360) {
            part.weight += weight;
            for (sum, channel) in part.sum.iter_mut().zip([r, g, b]) {
                *sum += f64::from(channel) * weight;
            }
            whole += weight;
        }
    }
    if whole < f64::from(picture.width() * picture.height()) * 0.03 {
        return None;
    }
    let mut order: Vec<(usize, Part)> = parts.into_iter().enumerate().collect();
    order.sort_by(|a, b| b.1.weight.total_cmp(&a.1.weight));
    let least = order.first()?.1.weight * 0.05;
    let mut picked: Vec<(usize, u32)> = Vec::new();
    for (at, part) in order {
        let near = |other: usize| {
            let apart = at.abs_diff(other);
            apart.min(PARTS - apart) < 2
        };
        if part.weight <= least || picked.iter().any(|(other, _)| near(*other)) {
            continue;
        }
        let color = part.sum.iter().fold(0, |rgb, sum| {
            (rgb << 8) | (sum / part.weight).round().clamp(0., 255.) as u32
        });
        picked.push((at, color));
        if picked.len() == 4 {
            break;
        }
    }
    // A cover of one or two hues gets their neighbours for the rest.
    let mut colors = around(picked.first()?.1);
    for (slot, (_, color)) in colors.iter_mut().zip(picked) {
        *slot = color;
    }
    Some(colors)
}

fn read(path: &Path) -> Option<Palette> {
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
        palette_of(&picture.thumbnail(SIDE, SIDE).to_rgb8())
    })
    .ok()
    .flatten()
}

/// The ground under the lyrics, from its top to its bottom: the cover's colours
/// deep enough for white words in either theme.
pub(in crate::ui) fn deep(colors: Palette) -> Background {
    let [first, second, ..] = colors;
    let [top, low]: [Hsla; 2] = [(first, 0.3), (second, 0.2)].map(|(color, lightness)| {
        let ground = toned(color, (0.35, 0.7), (lightness - 0.06, lightness));
        rgb(readable(accent_rgb_from(ground), 0xff_ffff, 7.)).into()
    });
    linear_gradient(180., linear_color_stop(top, 0.), linear_color_stop(low, 1.))
}

/// The big soft spots of the background.
pub(in crate::ui) fn spots(colors: Palette, dark: bool) -> [Hsla; 4] {
    colors.map(|color| {
        if dark {
            toned(color, (0.5, 0.85), (0.42, 0.55)).opacity(0.75)
        } else {
            toned(color, (0.65, 1.), (0.66, 0.76)).opacity(0.75)
        }
    })
}

/// The theme with the music's colours in it: the accent, and surfaces the
/// background shines through.
fn tinted(base: &Theme, colors: Palette) -> Theme {
    let dark = base.is_dark();
    let first: Hsla = rgb(colors.first().copied().unwrap_or_default()).into();
    let background = base
        .background
        .blend(first.opacity(if dark { 0.14 } else { 0.1 }));
    let vivid = if dark {
        toned(accent_rgb_from(first), (0.5, 0.92), (0.58, 0.7))
    } else {
        toned(accent_rgb_from(first), (0.5, 0.92), (0.36, 0.48))
    };
    let accent = readable(accent_rgb_from(vivid), accent_rgb_from(background), WCAG_AA);
    let ink = if contrast(0xff_ffff, accent) >= 3. {
        gpui_kit::white()
    } else {
        gpui_kit::black().opacity(0.88)
    };
    let mut theme = base.clone();
    let fg = theme.foreground;
    let accent: Hsla = rgb(accent).into();
    theme.background = background;
    theme.primary = accent;
    theme.primary_hover = accent.blend(ink.opacity(0.12));
    theme.primary_foreground = ink;
    theme.ring = accent;
    theme.muted_foreground = fg.opacity(if dark { 0.68 } else { 0.7 });
    theme.popover = if dark {
        gpui_kit::white().opacity(0.07)
    } else {
        gpui_kit::white().opacity(0.6)
    };
    theme.secondary = fg.opacity(if dark { 0.09 } else { 0.07 });
    theme.secondary_hover = fg.opacity(if dark { 0.14 } else { 0.11 });
    theme
}

impl QiroApp {
    /// The colours of the picture at `path`; the outer `None` while it is
    /// being read, the inner for a grey one.
    pub(in crate::ui) fn cover_palette(
        &mut self,
        path: &Path,
        cx: &mut Context<Self>,
    ) -> Option<Option<Palette>> {
        match self.music.tints.read.get(path) {
            Some(Tint::Ready(colors)) => return Some(*colors),
            Some(Tint::Loading { .. }) => return None,
            None => {}
        }
        let key = path.to_path_buf();
        let task = self.spawn_screen(cx, async move |this, cx| {
            let asked = key.clone();
            let colors = cx.background_spawn(async move { read(&asked) }).await;
            this.update(cx, |this, cx| {
                this.music.tints.read.insert(key, Tint::Ready(colors));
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
        let colors = match self.tint_cover(playing, cx) {
            Ok(Some(path)) => self.cover_palette(&path, cx),
            Ok(None) => Some(None),
            Err(()) => None,
        };
        let plain = around(accent_rgb_from(cx.theme().primary));
        let to = match colors {
            Some(colors) => colors.unwrap_or(plain),
            // The old colours stay until the new cover is read.
            None if self.music.tints.to == Palette::default() => plain,
            None => self.music.tints.to,
        };
        let moving = self.music.tints.head_for(to, animate, now);
        let theme = cx.theme();
        let made = Made {
            colors: self.music.tints.colors(now),
            background: theme.background,
            foreground: theme.foreground,
        };
        if self.music.tints.look.as_ref().map(|look| look.0) != Some(made) {
            let look = Rc::new(tinted(theme, made.colors));
            self.music.tints.look = Some((made, look));
        }
        moving
    }

    /// The colours of now, for what is painted with them.
    pub(in crate::ui) fn music_colors(&self) -> Palette {
        self.music.tints.colors(Instant::now())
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

    use super::{palette_of, turned};
    use qiro::theme_colorize::Hsl;

    #[test]
    fn a_covers_strongest_hue_leads_its_palette() {
        let picture = image::RgbImage::from_fn(10, 10, |x, _| {
            image::Rgb(if x < 7 { [200, 30, 30] } else { [30, 30, 200] })
        });
        let [first, second, ..] = palette_of(&picture).expect("a coloured picture");
        assert_eq!((first, second), (0xc81e1e, 0x1e1ec8));
    }

    #[test]
    fn a_grey_cover_has_no_palette() {
        let picture = image::RgbImage::from_pixel(10, 10, image::Rgb([90, 90, 90]));
        assert_eq!(palette_of(&picture), None);
    }

    #[test]
    fn a_turned_colour_keeps_its_strength() {
        let (before, after) = (Hsl::of(0xc81e1e), Hsl::of(turned(0xc81e1e, 120.)));
        assert!((before.saturation - after.saturation).abs() < 0.02);
        assert!((after.hue - 120.).abs() < 2.);
    }
}
