//! The TON wallet card face, painted as paths and turned glyphs so the
//! whole card can slide out of the balance pill and turn (Qiro
//! `wallet/wallet_card_gradient.cpp` and `Card::paintFace` in
//! `wallet/wallet_content.cpp`, sizes from `wallet/wallet.style`).
#![deny(clippy::indexing_slicing)]

use super::app_theme::wallet_card::{LIGHT as SOFT_COLOR, QR_INK, QR_PLATE_END, SWEEP};
use gpui_kit::*;

/// `walletPanelSize.width` 392 less `walletCardMargin` 40 + 40.
pub(super) const CARD_W: f32 = 312.;
/// `walletCardHeight`.
pub(super) const CARD_H: f32 = 190.;
/// `walletCardRadius`.
const RADIUS: f32 = 16.;
/// `walletCardSoftness`: the light in the middle.
const SOFTNESS: f32 = 55.;
/// `walletCardContentLeft`, `walletCardBalanceTop`, `walletCardMarkSize`,
/// `walletCardIconMargin` right.
const CONTENT_LEFT: f32 = 20.;
const BALANCE_TOP: f32 = 70.;
const MARK: f32 = 20.;
const MARK_GAP: f32 = 6.;
/// `walletCardNameBottom`: from the card's bottom to the name's baseline.
const NAME_BOTTOM: f32 = 17.;
/// `walletCardAddressSkip`, `walletCardAddressRight`, and the 9px font's
/// line.
const ADDRESS_TOP: f32 = 13.;
const ADDRESS_RIGHT: f32 = 14.;
const ADDRESS_LINE: f32 = 11.;
/// `walletCardQrSize`, `walletCardQrRadius`, `walletCardQrRight`,
/// `walletCardQrTop`.
const QR_W: f32 = 46.;
const QR_H: f32 = 36.;
const QR_RADIUS: f32 = 10.;
const QR_RIGHT: f32 = 42.;
const QR_TOP: f32 = 72.;
/// The plate's light, white to `0xbbbdc0` at 0.88 (`PaintCardQrPlate`).
const QR_ANGLE: f32 = 119.72;
const QR_ALPHA: f32 = 0.88;
/// How the light fades from the middle out (`kSoftness`).
const SOFT: [(f32, f32); 12] = [
    (0., 1.),
    (0.09, 0.87),
    (0.18, 0.69),
    (0.27, 0.46),
    (0.36, 0.33),
    (0.45, 0.24),
    (0.55, 0.18),
    (0.64, 0.15),
    (0.73, 0.11),
    (0.82, 0.05),
    (0.91, 0.03),
    (1., 0.),
];
/// Steps the sweep and the light are drawn in.
const WEDGES_PER_STOP: usize = 3;
const DISCS: usize = 24;

/// What the card says.
#[derive(Clone)]
pub(super) struct Face {
    pub(super) name: SharedString,
    pub(super) whole: SharedString,
    pub(super) fraction: SharedString,
    /// The address in groups of four, on two lines.
    pub(super) address: Option<(SharedString, SharedString)>,
}

/// Where the card is: its centre in the window, its turn in degrees
/// (clockwise), how far it is stretched along and across, and how solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    pub(super) center: Point<f32>,
    pub(super) angle: f32,
    pub(super) along: f32,
    pub(super) across: f32,
    pub(super) alpha: f32,
}

type P = (f32, f32);

/// Card space to window space.
#[derive(Clone, Copy)]
struct Affine {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    tx: f32,
    ty: f32,
}

impl Affine {
    fn of(pose: &Pose) -> Self {
        let (s, c) = pose.angle.to_radians().sin_cos();
        let (a, b, c, d) = (
            c * pose.along,
            -s * pose.across,
            s * pose.along,
            c * pose.across,
        );
        let (hx, hy) = (CARD_W / 2., CARD_H / 2.);
        Self {
            a,
            b,
            c,
            d,
            tx: pose.center.x - (a * hx + b * hy),
            ty: pose.center.y - (c * hx + d * hy),
        }
    }

    fn at(&self, (x, y): P) -> Point<Pixels> {
        point(
            px(self.a * x + self.b * y + self.tx),
            px(self.c * x + self.d * y + self.ty),
        )
    }

    /// The same, turned a further 90° clockwise (the address column).
    fn turned(self) -> Self {
        Self {
            a: self.b,
            b: -self.a,
            c: self.d,
            d: -self.c,
            ..self
        }
    }

    /// Moves glyphs laid out flat from `anchor` onto the card: about the
    /// anchor, in scaled pixels.
    fn glyphs(&self, anchor: Point<Pixels>, scale: f32) -> TransformationMatrix {
        let (x, y) = (f32::from(anchor.x) * scale, f32::from(anchor.y) * scale);
        TransformationMatrix {
            rotation_scale: [[self.a, self.b], [self.c, self.d]],
            translation: [x - (self.a * x + self.b * y), y - (self.c * x + self.d * y)],
        }
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Vec<P> {
    vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
}

fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<P> {
    const STEPS: usize = 6;
    let corners = [
        (x + w - r, y + r, -90.),
        (x + w - r, y + h - r, 0.),
        (x + r, y + h - r, 90.),
        (x + r, y + r, 180.),
    ];
    corners
        .into_iter()
        .flat_map(|(cx, cy, from): (f32, f32, f32)| {
            (0..=STEPS).map(move |i| {
                let a = (from + 90. * i as f32 / STEPS as f32).to_radians();
                (cx + r * a.cos(), cy + r * a.sin())
            })
        })
        .collect()
}

fn circle(center: P, r: f32) -> Vec<P> {
    const STEPS: usize = 48;
    (0..STEPS)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / STEPS as f32;
            (center.0 + r * a.cos(), center.1 + r * a.sin())
        })
        .collect()
}

fn ring<T>(points: &[T]) -> impl Iterator<Item = (&T, &T)> {
    points.iter().zip(points.iter().cycle().skip(1))
}

/// `subject` cut to the convex `clip` (Sutherland–Hodgman).
fn clip(subject: Vec<P>, clip: &[P]) -> Vec<P> {
    let area: f32 = ring(clip).map(|(p, q)| p.0 * q.1 - q.0 * p.1).sum();
    let orient = area.signum();
    let mut out = subject;
    for (a, b) in ring(clip) {
        let side = |p: &P| orient * ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0));
        let input = std::mem::take(&mut out);
        for (p, q) in ring(&input) {
            let (sp, sq) = (side(p), side(q));
            if sp >= 0. {
                out.push(*p);
            }
            if (sp >= 0.) != (sq >= 0.) {
                let k = sp / (sp - sq);
                out.push((p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k));
            }
        }
    }
    out
}

fn fill(window: &mut Window, affine: &Affine, points: &[P], color: impl Into<Background>) {
    if points.len() < 3 {
        return;
    }
    let points: Vec<Point<Pixels>> = points.iter().map(|p| affine.at(*p)).collect();
    let mut path = PathBuilder::fill();
    path.add_polygon(&points, true);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn stroke(window: &mut Window, affine: &Affine, points: &[P], width: f32, color: Hsla) {
    let points: Vec<Point<Pixels>> = points.iter().map(|p| affine.at(*p)).collect();
    let mut path = PathBuilder::stroke(px(width));
    path.add_polygon(&points, false);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn sweep(i: usize) -> Rgba {
    rgb(SWEEP.get(i % SWEEP.len()).copied().unwrap_or(SOFT_COLOR))
}

fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    let lerp = |x: f32, y: f32| x + (y - x) * k;
    Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: 1.,
    }
}

fn average() -> Rgba {
    let n = SWEEP.len() as f32;
    let sum = (0..SWEEP.len())
        .map(sweep)
        .fold((0., 0., 0.), |s, c| (s.0 + c.r, s.1 + c.g, s.2 + c.b));
    Rgba {
        r: sum.0 / n,
        g: sum.1 / n,
        b: sum.2 / n,
        a: 1.,
    }
}

/// How strong the light is `at` (0 middle, 1 edge) of its radius.
fn softness(at: f32) -> f32 {
    SOFT.windows(2)
        .find_map(|pair| match pair {
            [(x0, y0), (x1, y1)] if at <= *x1 => {
                Some(y0 + (y1 - y0) * ((at - x0) / (x1 - x0)).clamp(0., 1.))
            }
            _ => None,
        })
        .unwrap_or(0.)
}

/// The alpha of each disc, outermost first, so stacked they give
/// `softness` across the radius.
fn disc_alphas() -> Vec<f32> {
    let mut outer = 0.;
    (0..DISCS)
        .rev()
        .map(|j| {
            let target = softness((j as f32 + 0.5) / DISCS as f32);
            let alpha = (1. - (1. - target) / (1. - outer)).max(0.);
            outer = target;
            alpha
        })
        .collect()
}

fn with_alpha(color: Rgba, alpha: f32) -> Hsla {
    Hsla::from(color).opacity(alpha)
}

/// The background: the conic sweep with the light in the middle.
fn paint_background(window: &mut Window, affine: &Affine, alpha: f32) {
    let outline = rounded_rect(0., 0., CARD_W, CARD_H, RADIUS);
    fill(window, affine, &outline, with_alpha(average(), alpha));
    let center = (CARD_W / 2., CARD_H / 2.);
    let reach = CARD_W + CARD_H;
    let step = 360. / (SWEEP.len() * WEDGES_PER_STOP) as f32;
    let ray = |deg: f32| {
        let a = deg.to_radians();
        (center.0 + reach * a.sin(), center.1 - reach * a.cos())
    };
    for k in 0..SWEEP.len() * WEDGES_PER_STOP {
        let from = k as f32 * step;
        let wedge = clip(vec![center, ray(from), ray(from + step)], &outline);
        let i = k / WEDGES_PER_STOP;
        let within = ((k % WEDGES_PER_STOP) as f32 + 0.5) / WEDGES_PER_STOP as f32;
        fill(
            window,
            affine,
            &wedge,
            with_alpha(mix(sweep(i), sweep(i + 1), within), alpha),
        );
    }
    let light = rgb(SOFT_COLOR);
    for (j, a) in (0..DISCS).rev().zip(disc_alphas()) {
        let r = (j as f32 + 1.) / DISCS as f32 * SOFTNESS;
        fill(
            window,
            affine,
            &circle(center, r),
            with_alpha(light, a * alpha),
        );
    }
}

/// The QR plate and its glyph on the right.
fn paint_qr(window: &mut Window, affine: &Affine, angle: f32, alpha: f32) {
    let (x, y) = (CARD_W - QR_RIGHT - QR_W, QR_TOP);
    let light = linear_gradient(
        (QR_ANGLE + angle).rem_euclid(360.),
        linear_color_stop(white().opacity(QR_ALPHA * alpha), 0.0799),
        linear_color_stop(with_alpha(rgb(QR_PLATE_END), QR_ALPHA * alpha), 0.922),
    );
    fill(
        window,
        affine,
        &rounded_rect(x, y, QR_W, QR_H, QR_RADIUS),
        light,
    );
    // An 18px QR mark: three finder squares and a few modules.
    let side = 18.;
    let (ox, oy) = (x + (QR_W - side) / 2., y + (QR_H - side) / 2.);
    let ink = with_alpha(rgb(QR_INK), alpha);
    let mut cell =
        |cx: f32, cy: f32, w: f32| fill(window, affine, &rect(ox + cx, oy + cy, w, w), ink);
    for (fx, fy) in [(0., 0.), (11., 0.), (0., 11.)] {
        cell(fx + 2., fy + 2., 3.);
    }
    for (mx, my) in [(11., 11.), (15., 11.), (11., 15.), (15., 15.), (13., 13.)] {
        cell(mx, my, 3.);
    }
    for (fx, fy) in [(0., 0.), (11., 0.), (0., 11.)] {
        let square = rect(ox + fx + 0.75, oy + fy + 0.75, 5.5, 5.5);
        let mut closed = square.clone();
        closed.extend(square.first().copied());
        stroke(window, affine, &closed, 1.5, ink);
    }
}

/// The TON mark before the balance (`IconCurrencyMono`).
fn paint_mark(window: &mut Window, affine: &Affine, scale: f32, alpha: f32) {
    let (x, y) = (CONTENT_LEFT, BALANCE_TOP + 4.);
    let at = |u: f32, v: f32| (x + u * MARK, y + v * MARK);
    let width = MARK * 0.11 * scale;
    let ink = white().opacity(alpha);
    let outline = [at(0.14, 0.2), at(0.86, 0.2), at(0.5, 0.88), at(0.14, 0.2)];
    stroke(window, affine, &outline, width, ink);
    stroke(window, affine, &[at(0.5, 0.2), at(0.5, 0.88)], width, ink);
}

struct Line<'a> {
    text: SharedString,
    size: f32,
    height: f32,
    weight: FontWeight,
    mono: bool,
    color: Hsla,
    /// At most this wide; cut with an ellipsis past it.
    max: Option<f32>,
    affine: &'a Affine,
    /// The line box's top-left, in card space.
    at: P,
}

fn shape(window: &Window, text: SharedString, size: f32, run: &TextRun) -> ShapedLine {
    let run = TextRun {
        len: text.len(),
        ..run.clone()
    };
    window
        .text_system()
        .shape_line(text, px(size), &[run], None)
}

fn paint_line(line: Line, window: &mut Window, cx: &mut App) {
    let mut font = window.text_style().font();
    font.weight = line.weight;
    if line.mono {
        font.family = super::message_text::MONO_FONT.into();
    }
    let run = TextRun {
        len: 0,
        font,
        color: line.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let mut shaped = shape(window, line.text.clone(), line.size, &run);
    if let Some(max) = line.max {
        let chars: Vec<char> = line.text.chars().collect();
        let mut keep = chars.len();
        while f32::from(shaped.width) > max && keep > 1 {
            keep -= 1;
            let cut: String = chars.iter().take(keep).chain(['…'].iter()).collect();
            shaped = shape(window, cut.into(), line.size, &run);
        }
    }
    let anchor = line.affine.at(line.at);
    let turn = line.affine.glyphs(anchor, window.scale_factor());
    let height = px(line.height);
    let painted = window.with_sprite_transformation(turn, |window| {
        shaped.paint(anchor, height, TextAlign::Left, None, window, cx)
    });
    if let Err(error) = painted {
        log::debug!("wallet card text: {error}");
    }
}

/// The card at `pose`.
pub(super) fn paint_card(face: &Face, pose: &Pose, window: &mut Window, cx: &mut App) {
    let affine = Affine::of(pose);
    let alpha = pose.alpha;
    paint_background(window, &affine, alpha);
    paint_qr(window, &affine, pose.angle, alpha);
    paint_mark(window, &affine, pose.along.min(pose.across), alpha);
    let ink = white().opacity(alpha);
    let line = |text: SharedString, size: f32, height: f32, at: P| Line {
        text,
        size,
        height,
        weight: FontWeight::SEMIBOLD,
        mono: false,
        color: ink,
        max: None,
        affine: &affine,
        at,
    };
    // The balance, 22 and 16 semibold on one baseline.
    let left = CONTENT_LEFT + MARK + MARK_GAP;
    let whole_w = {
        let whole = line(face.whole.clone(), 22., 28., (left, BALANCE_TOP));
        let mut font = window.text_style().font();
        font.weight = FontWeight::SEMIBOLD;
        let run = TextRun {
            len: 0,
            font,
            color: ink,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let width = f32::from(shape(window, face.whole.clone(), 22., &run).width);
        paint_line(whole, window, cx);
        width
    };
    if !face.fraction.is_empty() {
        // Lowered so both sizes share the baseline.
        let drop = (22. - 16.) * 0.345;
        paint_line(
            line(
                face.fraction.clone(),
                16.,
                28.,
                (left + whole_w, BALANCE_TOP + drop),
            ),
            window,
            cx,
        );
    }
    // The address down the right edge, turned, as Qiro writes it.
    let strip = CARD_W - ADDRESS_RIGHT - 2. * ADDRESS_LINE;
    if let Some((first, second)) = &face.address {
        let turned = affine.turned();
        for (text, column) in [
            (first, CARD_W - ADDRESS_RIGHT),
            (second, CARD_W - ADDRESS_RIGHT - ADDRESS_LINE),
        ] {
            paint_line(
                Line {
                    text: text.clone(),
                    size: 9.,
                    height: ADDRESS_LINE,
                    mono: true,
                    color: white().opacity(0.7 * alpha),
                    affine: &turned,
                    at: (ADDRESS_TOP, -column),
                    ..line(SharedString::default(), 0., 0., (0., 0.))
                },
                window,
                cx,
            );
        }
    }
    // The name over the bottom-left, its baseline 17 up.
    let name_top = CARD_H - NAME_BOTTOM - 12.5;
    paint_line(
        Line {
            max: Some(strip - 8. - CONTENT_LEFT),
            ..line(face.name.clone(), 13., 16., (CONTENT_LEFT, name_top))
        },
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui_kit::*` carries gpui's own `test` macro; keep Rust's.
    use std::prelude::v1::test;

    #[test]
    fn the_light_stacks_to_its_curve() {
        // Discs drawn outermost first leave the middle almost solid and
        // the edge clear.
        let alphas = disc_alphas();
        let middle = alphas.iter().fold(0., |seen, a| seen + (1. - seen) * a);
        assert!((middle - softness(0.5 / DISCS as f32)).abs() < 1e-3);
        assert!(alphas.iter().all(|a| (0. ..=1.).contains(a)));
    }

    #[test]
    fn a_wedge_is_cut_to_the_card() {
        let outline = rounded_rect(0., 0., CARD_W, CARD_H, RADIUS);
        let wedge = clip(vec![(156., 95.), (156., -400.), (190., -400.)], &outline);
        assert!(wedge.len() >= 3);
        assert!(
            wedge
                .iter()
                .all(|(x, y)| (-1e-3..=CARD_W).contains(x) && *y >= -1e-3)
        );
    }

    #[test]
    fn the_card_maps_to_its_pose() {
        let pose = Pose {
            center: point(500., 300.),
            angle: -90.,
            along: 0.5,
            across: 0.5,
            alpha: 1.,
        };
        let affine = Affine::of(&pose);
        // Turned a quarter left, the card's right end points up.
        let right = affine.at((CARD_W, CARD_H / 2.));
        assert!((f32::from(right.x) - 500.).abs() < 1e-3);
        assert!((f32::from(right.y) - (300. - CARD_W / 4.)).abs() < 1e-3);
    }
}
