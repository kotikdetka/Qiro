//! The timed words of a song, filled in as they are sung.
//!
//! Carried over from the author's own Telegram Desktop build
//! (`LyricsView`; GPL-3.0-or-later, see THIRD_PARTY.md): the line being
//! sung stays in place while the text glides under it, the ink runs across
//! its words with a soft edge, and the others recede with their distance.
//! Scrolling by hand holds the text for three seconds; a click seeks to
//! the line, or to the word when its time is known. Text without times
//! looks the same, at one strength, and is scrolled by hand.
#![deny(clippy::indexing_slicing)]

use super::*;
use gpui_kit::{ContentMask, TextAlign, TextRun, WrappedLine};
use qiro::lyrics::Lyrics;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long a scroll by hand holds the text.
const HOLD: Duration = Duration::from_secs(3);
/// The engine's position is good for this long without a newer one.
const FRESH: Duration = Duration::from_millis(600);
/// A line lights up a moment before its first word.
const LEAD_MS: u64 = 120;
/// Slices of the ink's soft edge.
const SLICES: usize = 8;

/// From the sides of the ground to the words.
const INSET: f32 = 24.;
/// The words of the current line that are still to come.
const UNSUNG: f32 = 0.62;
/// Every line of a text without times.
const UNTIMED: f32 = 0.84;

/// The two sizes: the column beside the chat and the open player.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Stage {
    pub(super) big: bool,
}

impl Stage {
    fn text(self) -> (f32, f32) {
        if self.big { (36., 44.) } else { (24., 32.) }
    }

    fn margin(self) -> f32 {
        if self.big { 32. } else { 16. }
    }

    fn feather(self) -> f32 {
        if self.big { 16. } else { 10. }
    }

    /// Where the line being sung stands, from the top.
    fn anchor(self, height: f32) -> f32 {
        height * if self.big { 0.4 } else { 0.5 }
    }

    /// The strength of a line `distance` lines from the one being sung.
    fn rest(self, distance: usize, past: bool) -> f32 {
        let step = 0.04 * distance as f32;
        (if past { 0.5 } else { 0.62 } - step).max(0.36)
    }

    /// Lines melt into the edges, into the upper one only as far as text is
    /// `hidden` above it: the first lines are read before anything moves.
    fn edge(self, y: f32, height: f32, hidden: f32) -> f32 {
        let smooth = |t: f32| {
            let t = t.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let (upper, lower) = if self.big {
            (height * 0.2, height * 0.28)
        } else {
            let fade = 28f32.min((height / 5.).max(1.));
            (fade, fade)
        };
        let upper = upper.max(1.);
        let above = (hidden / upper).clamp(0., 1.);
        let top = 1. - above * (1. - smooth(y / upper));
        top * smooth((height - y) / lower.max(1.))
    }
}

/// What the player says now.
#[derive(Clone, Copy)]
pub(super) struct Playing {
    pub(super) at_ms: u64,
    pub(super) speed: f64,
    pub(super) moving: bool,
}

/// A song's timed text and where it stands on screen.
pub(in crate::ui) struct Karaoke {
    pub(super) lyrics: Lyrics,
    motion: RefCell<Motion>,
}

impl PartialEq for Karaoke {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

/// Everything that moves, kept from one frame to the next.
struct Motion {
    /// The engine's last word, and when it came.
    heard: (u64, Instant),
    /// The last frame.
    last: Instant,
    /// The content's offset; `None` before the first frame.
    scroll: Option<f32>,
    /// A scroll by hand holds the text until then.
    held: Option<Instant>,
    /// How much each line is the one being sung, 0 to 1.
    weights: Vec<f32>,
    /// Line heights at this width and size.
    heights: Vec<f32>,
    laid: Option<(f32, bool)>,
    /// Still on its way somewhere: another frame is due.
    settling: bool,
    /// Where each painted row stands, for a click.
    rows: Vec<Row>,
    /// The middle of the line being sung, from the text's top.
    sung_at: Option<f32>,
}

/// One painted row of a line.
struct Row {
    bounds: Bounds<Pixels>,
    line: usize,
    /// The bytes of the line's text on this row.
    from: usize,
    to: usize,
    rtl: bool,
}

impl Karaoke {
    pub(super) fn new(lyrics: Lyrics) -> Self {
        let now = Instant::now();
        let weights = vec![0.; lyrics.lines.len()];
        Self {
            lyrics,
            motion: RefCell::new(Motion {
                heard: (0, now),
                last: now,
                scroll: None,
                held: None,
                weights,
                heights: Vec::new(),
                laid: None,
                settling: false,
                rows: Vec::new(),
                sung_at: None,
            }),
        }
    }

    /// The same song's text with its times found: it goes on from where
    /// `old` stands.
    pub(super) fn in_place_of(old: &Self, lyrics: Lyrics) -> Self {
        let mut new = Self::new(lyrics);
        // Timed text opens at the line being sung, where the old one stood:
        // its verses may have come in between.
        if !(old.lyrics.synced && new.lyrics.synced)
            && let Ok(old) = old.motion.try_borrow()
        {
            new.motion.get_mut().scroll = old.scroll;
        }
        new
    }

    /// The text has not come to rest.
    pub(super) fn settling(&self) -> bool {
        self.motion.try_borrow().is_ok_and(|motion| motion.settling)
    }

    /// Where the line being sung stood a frame ago, from the text's top;
    /// `None` for a text without times.
    pub(super) fn sung_at(&self) -> Option<f32> {
        self.motion.try_borrow().ok()?.sung_at
    }

    /// The player's time between two reports of the engine.
    fn live(motion: &mut Motion, playing: Playing, now: Instant) -> u64 {
        if motion.heard.0 != playing.at_ms {
            motion.heard = (playing.at_ms, now);
        }
        if !playing.moving {
            return playing.at_ms;
        }
        let passed = now.duration_since(motion.heard.1).min(FRESH);
        playing.at_ms + (passed.as_secs_f64() * 1000. * playing.speed) as u64
    }

    /// The time to seek to for a click at `point`.
    fn at_point(&self, point: Point<Pixels>) -> Option<u64> {
        let motion = self.motion.try_borrow().ok()?;
        let row = motion.rows.iter().find(|row| {
            point.y >= row.bounds.top() - px(6.) && point.y < row.bounds.bottom() + px(6.)
        })?;
        let line = self.lyrics.lines.get(row.line)?;
        let along =
            f32::from(point.x - row.bounds.left()) / f32::from(row.bounds.size.width).max(1.);
        if !(0. ..=1.).contains(&along) {
            return line.at_ms;
        }
        let along = if row.rtl { 1. - along } else { along };
        let byte = row.from + ((row.to - row.from) as f32 * along) as usize;
        let word = line
            .words
            .iter()
            .find(|word| (word.from..word.to).contains(&byte));
        word.map_or(line.at_ms, |word| Some(word.start_ms))
    }

    fn scroll_by(&self, delta: f32) {
        if let Ok(mut motion) = self.motion.try_borrow_mut() {
            motion.scroll = motion.scroll.map(|scroll| scroll - delta);
            motion.held = Some(Instant::now() + HOLD);
        }
    }

    fn follow(&self) {
        if let Ok(mut motion) = self.motion.try_borrow_mut() {
            motion.held = None;
        }
    }

    fn paint(
        &self,
        stage: Stage,
        playing: Playing,
        ink: Hsla,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Ok(mut motion) = self.motion.try_borrow_mut() else {
            return;
        };
        let motion = &mut *motion;
        let lines = &self.lyrics.lines;
        let (size, leading) = stage.text();
        let width = (f32::from(bounds.size.width) - 2. * INSET).max(1.);
        let height = f32::from(bounds.size.height);
        let mut font = window.text_style().font();
        font.weight = FontWeight::BOLD;
        let shape = |text: &str, color: Hsla, window: &Window| -> Option<WrappedLine> {
            let shown: SharedString = text.to_owned().into();
            let run = TextRun {
                len: shown.len(),
                font: font.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_text(shown, px(size), &[run], Some(px(width)), None)
                .ok()?
                .into_iter()
                .next()
        };
        let synced = self.lyrics.synced;
        if motion.laid != Some((width, stage.big)) {
            // Laid out anew: the old offset points elsewhere.
            if motion.laid.replace((width, stage.big)).is_some() {
                motion.scroll = None;
            }
            motion.heights = lines
                .iter()
                .map(|line| {
                    if !synced && line.text.is_empty() {
                        return leading / 2.;
                    }
                    let rows =
                        shape(&line.text, ink, window).map_or(1, |l| l.wrap_boundaries().len() + 1);
                    rows as f32 * leading + 24.
                })
                .collect();
        }

        // Where the text should stand.
        let now = Instant::now();
        let dt = now.duration_since(motion.last).as_secs_f32().min(0.1);
        motion.last = now;
        let at = Self::live(motion, playing, now);
        let current = self.lyrics.current(at + LEAD_MS);
        // Between two lines the text stays with the last one sung.
        let near = self.lyrics.started(at + LEAD_MS);
        let anchor = stage.anchor(height);
        let middle = |line: usize| {
            let above: f32 = motion.heights.iter().take(line).sum();
            above + motion.heights.get(line).copied().unwrap_or(0.) / 2.
        };
        let least = anchor - stage.margin();
        let most = middle(lines.len().saturating_sub(1)).max(least);
        let target = if synced {
            middle(near.unwrap_or(0)).max(least)
        } else {
            motion.scroll.unwrap_or(least).clamp(least, most)
        };
        let still = crate::ui::motion::interface_animations_off();
        let held = motion.held.is_some_and(|until| now < until);
        let scroll = match motion.scroll {
            Some(scroll) if held || !synced => scroll.clamp(least, most),
            Some(scroll) if !still && (target - scroll).abs() > 0.1 => {
                scroll + (target - scroll) * (1. - (-dt * 6.5).exp())
            }
            _ => target,
        };
        let opening = motion.scroll.is_none();
        motion.scroll = Some(scroll);
        motion.sung_at = synced.then(|| anchor - scroll + middle(near.unwrap_or(0)));
        motion.settling = (held && synced) || (scroll - target).abs() > 0.1;
        let fade = if still || opening {
            1.
        } else {
            1. - (-dt * 9.).exp()
        };
        for (line, weight) in motion.weights.iter_mut().enumerate() {
            let goal = if Some(line) == current { 1. } else { 0. };
            *weight += (goal - *weight) * fade;
            if (goal - *weight).abs() < 0.002 {
                *weight = goal;
            } else {
                motion.settling = true;
            }
        }

        // The lines in view.
        motion.rows.clear();
        let scale = window.scale_factor();
        let snap = |v: f32| (v * scale).round() / scale;
        let mut top = anchor - scroll;
        for (ix, line) in lines.iter().enumerate() {
            let tall = motion.heights.get(ix).copied().unwrap_or(leading);
            let here = top;
            top += tall;
            if here + tall < 0. {
                continue;
            }
            if here > height {
                break;
            }
            if line.text.is_empty() {
                continue;
            }
            let weight = motion.weights.get(ix).copied().unwrap_or(0.);
            let rest = if synced {
                let past = near.is_some_and(|now| ix < now || (ix == now && current.is_none()));
                stage.rest(ix.abs_diff(near.unwrap_or(0)), past)
            } else {
                UNTIMED
            };
            let sung = rest + (1. - rest) * weight;
            let unsung = rest + (UNSUNG - rest) * weight;
            let filled = (Some(ix) == current && !still)
                .then(|| self.lyrics.progress(ix, at, LEAD_MS) * line.text.len() as f32);
            let Some(shaped) = shape(&line.text, ink, window) else {
                continue;
            };
            let rtl = qiro::text::is_rtl_text(&line.text);
            let align = match (stage.big, rtl) {
                (false, _) => TextAlign::Center,
                (true, true) => TextAlign::Right,
                (true, false) => TextAlign::Left,
            };
            let origin = point(
                bounds.left() + px(INSET),
                bounds.top() + px(snap(here + 12.)),
            );
            let mut starts = vec![(0usize, px(0.))];
            for wrap in shaped.wrap_boundaries() {
                if let Some(glyph) = shaped
                    .runs()
                    .get(wrap.run_ix)
                    .and_then(|run| run.glyphs.get(wrap.glyph_ix))
                {
                    starts.push((glyph.index, glyph.position.x));
                }
            }
            let ends = starts
                .iter()
                .copied()
                .skip(1)
                .chain([(shaped.len(), shaped.unwrapped_layout.width)]);
            for (n, ((from, left), (to, right))) in starts.iter().copied().zip(ends).enumerate() {
                let wide = f32::from(right - left).abs();
                let slack = (width - wide).max(0.);
                let x = match align {
                    TextAlign::Left => 0.,
                    TextAlign::Center => slack / 2.,
                    TextAlign::Right => slack,
                };
                let row = Bounds::new(
                    origin + point(px(x), px(n as f32 * leading)),
                    gpui_kit::size(px(wide), px(leading)),
                );
                let edge = stage.edge(
                    f32::from(row.center().y - bounds.top()),
                    height,
                    scroll - least,
                );
                // The ink's place on this row; none for a line of one colour.
                let ink_at = filled.and_then(|filled| {
                    if filled >= to as f32 {
                        return None;
                    }
                    if filled <= from as f32 {
                        return Some(None);
                    }
                    let byte = filled as usize;
                    let next = line
                        .text
                        .char_indices()
                        .map(|(at, _)| at)
                        .find(|at| *at > byte)
                        .unwrap_or(to)
                        .min(to);
                    let share = |at: usize| (at - from) as f32 / (to - from).max(1) as f32;
                    Some(Some(if rtl {
                        wide * (1. - share(byte.max(from)))
                    } else {
                        let x = |at| f32::from(shaped.unwrapped_layout.x_for_index(at) - left);
                        let start = (0..=byte)
                            .rev()
                            .find(|at| line.text.is_char_boundary(*at))
                            .unwrap_or(from);
                        let part = (filled - start as f32) / (next - start).max(1) as f32;
                        x(start) + (x(next) - x(start)) * part.clamp(0., 1.)
                    }))
                });
                let far = f32::from(bounds.size.width);
                let slices: Vec<(f32, f32, f32)> = match ink_at {
                    None => vec![(-far, far * 2., sung)],
                    Some(None) => vec![(-far, far * 2., unsung)],
                    Some(Some(x)) => {
                        let (before, after) = if rtl { (unsung, sung) } else { (sung, unsung) };
                        let feather = stage.feather();
                        let step = 2. * feather / SLICES as f32;
                        let mut slices = vec![(-far, x - feather, before)];
                        for n in 0..SLICES {
                            let from = x - feather + step * n as f32;
                            let mix = (n as f32 + 0.5) / SLICES as f32;
                            slices.push((from, from + step, before + (after - before) * mix));
                        }
                        slices.push((x + feather, far * 2., after));
                        slices
                    }
                };
                for (from, to, alpha) in slices {
                    let base = f32::from(row.left());
                    let (from, to) = (snap(base + from), snap(base + to));
                    if to <= from || alpha * edge < 0.004 {
                        continue;
                    }
                    let clip = Bounds::from_corners(
                        point(px(from), row.top()),
                        point(px(to), row.bottom()),
                    )
                    .intersect(&bounds);
                    let Some(inked) = shape(&line.text, ink.opacity(alpha * edge), window) else {
                        continue;
                    };
                    window.with_content_mask(Some(ContentMask::rect(clip)), |window| {
                        let area = Bounds::new(origin, gpui_kit::size(px(width), px(tall)));
                        // A glyph that fails to draw leaves a gap, not a crash.
                        let _ = inked.paint(origin, px(leading), align, Some(area), window, cx);
                    });
                }
                motion.rows.push(Row {
                    bounds: row,
                    line: ix,
                    from,
                    to,
                    rtl,
                });
            }
        }
    }
}

/// The text as an element that fills its place.
pub(super) fn karaoke(
    song: Rc<Karaoke>,
    stage: Stage,
    playing: Playing,
    ink: Hsla,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let synced = song.lyrics.synced;
    let line = song
        .lyrics
        .current(playing.at_ms + LEAD_MS)
        .and_then(|line| song.lyrics.lines.get(line))
        .map(|line| line.text.clone())
        .unwrap_or_default();
    let (painted, wheeled, clicked) = (song.clone(), song.clone(), song);
    div()
        .id("lyrics-karaoke")
        .debug_selector(|| "lyrics-karaoke".into())
        .flex_1()
        .min_h_0()
        .w_full()
        .when(synced, |text| text.cursor_pointer())
        .aria_label(line)
        .on_scroll(cx.listener(move |_, event: &ScrollEvent, _, cx| {
            wheeled.scroll_by(f32::from(event.delta.pixel_delta(px(48.)).y));
            cx.stop_propagation();
            cx.notify();
        }))
        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
            if let Some(at) = clicked.at_point(event.position()) {
                clicked.follow();
                this.seek_active_to(at as f64 / 1000., cx);
            }
        }))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| painted.paint(stage, playing, ink, bounds, window, cx),
            )
            .size_full(),
        )
        .into_any_element()
}
