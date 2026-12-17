//! The code's modules as one SVG path, rounded like tdesktop's lib_qr:
//! a module's outer corner is round where neither side neighbour is dark,
//! an inner corner between two dark neighbours is filled in, and the three
//! finder patterns are rounded squares. Shared by the box and the saved
//! card image.
#![deny(clippy::indexing_slicing)]

use std::fmt::Write as _;

/// The module grid of an encoded link.
pub(super) struct QrGrid {
    pub(super) size: usize,
    dark: Vec<bool>,
}

const FINDER: usize = 7;
const ROUND: f64 = 0.5;

impl QrGrid {
    /// `link` encoded at error correction M, the middle square under the
    /// logo left light (about 4 % of the modules, as Qiro clears it).
    pub(super) fn encode(link: &str) -> Option<QrGrid> {
        let code = qrcode::QrCode::with_error_correction_level(link.as_bytes(), qrcode::EcLevel::M)
            .ok()?;
        let size = code.width();
        let mut dark: Vec<bool> = code
            .to_colors()
            .into_iter()
            .map(|color| color == qrcode::Color::Dark)
            .collect();
        let (from, till) = blank_span(size);
        for y in from..till {
            for x in from..till {
                if let Some(cell) = dark.get_mut(y * size + x) {
                    *cell = false;
                }
            }
        }
        Some(QrGrid { size, dark })
    }

    #[cfg(test)]
    pub(super) fn from_rows(rows: &[&str]) -> QrGrid {
        QrGrid {
            size: rows.len(),
            dark: rows
                .iter()
                .flat_map(|row| row.chars().map(|c| c == '#'))
                .collect(),
        }
    }

    fn at(&self, x: isize, y: isize) -> bool {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return false;
        };
        x < self.size && y < self.size && self.dark.get(y * self.size + x).copied().unwrap_or(false)
    }

    fn in_finder(&self, x: usize, y: usize) -> bool {
        let far = self.size.saturating_sub(FINDER);
        (x < FINDER && y < FINDER) || (x >= far && y < FINDER) || (x < FINDER && y >= far)
    }

    /// The path in module units (the grid is `size` × `size`), every
    /// shape wound the same way so one nonzero fill covers seams.
    pub(super) fn path(&self) -> String {
        let mut d = String::new();
        let far = self.size.saturating_sub(FINDER) as f64;
        for (x, y) in [(0., 0.), (far, 0.), (0., far)] {
            finder(&mut d, x, y);
        }
        for y in 0..self.size {
            for x in 0..self.size {
                if self.in_finder(x, y) {
                    continue;
                }
                let (xi, yi) = (x as isize, y as isize);
                let n = |dx: isize, dy: isize| self.at(xi + dx, yi + dy);
                let (fx, fy) = (x as f64, y as f64);
                if n(0, 0) {
                    let round = |a: bool, b: bool| if a || b { 0. } else { ROUND };
                    module(
                        &mut d,
                        fx,
                        fy,
                        [
                            round(n(0, -1), n(-1, 0)),
                            round(n(0, -1), n(1, 0)),
                            round(n(0, 1), n(1, 0)),
                            round(n(0, 1), n(-1, 0)),
                        ],
                    );
                } else {
                    for (corner, (dx, dy)) in
                        [(-1, -1), (1, -1), (1, 1), (-1, 1)].iter().enumerate()
                    {
                        if n(0, *dy) && n(*dx, 0) && n(*dx, *dy) {
                            fillet(&mut d, fx, fy, corner);
                        }
                    }
                }
            }
        }
        d
    }
}

/// A square with per-corner radii (top left, top right, bottom right,
/// bottom left), clockwise.
fn module(d: &mut String, x: f64, y: f64, r: [f64; 4]) {
    let [tl, tr, br, bl] = r;
    let _ = write!(d, "M{} {}H{}", x + tl, y, x + 1. - tr);
    arc(d, tr, x + 1., y + tr);
    let _ = write!(d, "V{}", y + 1. - br);
    arc(d, br, x + 1. - br, y + 1.);
    let _ = write!(d, "H{}", x + bl);
    arc(d, bl, x, y + 1. - bl);
    let _ = write!(d, "V{}", y + tl);
    arc(d, tl, x + tl, y);
    d.push('Z');
}

fn arc(d: &mut String, r: f64, x: f64, y: f64) {
    if r > 0. {
        let _ = write!(d, "A{r} {r} 0 0 1 {x} {y}");
    }
}

/// The concave piece that joins two dark neighbours across a light
/// module's `corner` (0 top left, then clockwise).
fn fillet(d: &mut String, x: f64, y: f64, corner: usize) {
    let r = ROUND;
    let (cx, cy, sx, sy) = match corner {
        0 => (x, y, 1., 1.),
        1 => (x + 1., y, -1., 1.),
        2 => (x + 1., y + 1., -1., -1.),
        _ => (x, y + 1., 1., -1.),
    };
    // Clockwise like the modules: the first edge runs along x for the
    // top-left and bottom-right corners, along y for the other two.
    let (ax, ay, bx, by) = if sx * sy > 0. {
        (cx + sx * r, cy, cx, cy + sy * r)
    } else {
        (cx, cy + sy * r, cx + sx * r, cy)
    };
    let _ = write!(d, "M{cx} {cy}L{ax} {ay}A{r} {r} 0 0 0 {bx} {by}Z");
}

/// tdesktop's finder: a 7×7 rounded ring and a 3×3 rounded center.
fn finder(d: &mut String, x: f64, y: f64) {
    rounded(d, x, y, 7., 2., true);
    rounded(d, x + 1., y + 1., 5., 1.25, false);
    rounded(d, x + 2., y + 2., 3., 1., true);
}

/// A rounded square, clockwise (`true`) or counter-clockwise to cut a
/// hole.
fn rounded(d: &mut String, x: f64, y: f64, side: f64, r: f64, clockwise: bool) {
    let (x2, y2) = (x + side, y + side);
    if clockwise {
        let _ = write!(
            d,
            "M{} {y}H{}A{r} {r} 0 0 1 {x2} {}V{}A{r} {r} 0 0 1 {} {y2}H{}A{r} {r} 0 0 1 {x} {}V{}A{r} {r} 0 0 1 {} {y}Z",
            x + r,
            x2 - r,
            y + r,
            y2 - r,
            x2 - r,
            x + r,
            y2 - r,
            y + r,
            x + r,
        );
    } else {
        let _ = write!(
            d,
            "M{} {y}H{}A{r} {r} 0 0 0 {x} {}V{}A{r} {r} 0 0 0 {} {y2}H{}A{r} {r} 0 0 0 {x2} {}V{}A{r} {r} 0 0 0 {} {y}Z",
            x2 - r,
            x + r,
            y + r,
            y2 - r,
            x + r,
            x2 - r,
            y2 - r,
            y + r,
            x2 - r,
        );
    }
}

/// Qiro's app-icon "Q" (assets/icons/qiro-1024-fullbleed.png) in that
/// icon's 1024 box: the ring, cut by a thin gap at its lower right, and
/// the tail under it; the hole is drawn in ink.
const LOGO_RING: &str = "M754 636A273.5 273.5 0 1 0 510.5 785L512 641L550 636Z";
const LOGO_TAIL: &str = "M510.5 641H650A132 144 0 0 1 782 785H510.5Z";
const LOGO_HOLE: (f64, f64, f64) = (512., 504., 137.);
/// The Q's box in the icon (left, top, side) and its share of the disc.
const LOGO_BOX: (f64, f64, f64) = (237., 238., 547.);
const LOGO_IN_DISC: f64 = 0.62;
/// The disc over the code's middle, over the code's side (tdesktop
/// `kLogoRatio`).
const LOGO: f64 = 0.175;

/// The code in `ink` in module units, with Qiro's white "Q" on an ink
/// disc in the middle (where tdesktop and Qiro draw their plane).
/// The rows (and columns) `from..till` left light under the logo: a
/// quarter of the side, odd or even as the side is, so it sits centred.
fn blank_span(size: usize) -> (usize, usize) {
    let quarter = size / 4;
    let side = quarter - (size - quarter) % 2;
    let from = (size - side) / 2;
    (from, from + side)
}

pub(super) fn qr_body(grid: &QrGrid, ink: u32) -> String {
    let n = grid.size as f64;
    let disc = n * LOGO;
    let (left, top, side) = LOGO_BOX;
    let scale = disc * LOGO_IN_DISC / side;
    let (hx, hy, hr) = LOGO_HOLE;
    format!(
        r##"<path fill="#{ink:06X}" fill-rule="nonzero" d="{d}"/><circle cx="{c}" cy="{c}" r="{r}" fill="#{ink:06X}"/><g transform="translate({c} {c}) scale({scale}) translate({tx} {ty})"><path fill="#FFFFFF" d="{ring}"/><path fill="#FFFFFF" d="{tail}"/><circle cx="{hx}" cy="{hy}" r="{hr}" fill="#{ink:06X}"/></g>"##,
        d = grid.path(),
        c = n / 2.,
        r = disc / 2.,
        tx = -(left + side / 2.),
        ty = -(top + side / 2.),
        ring = LOGO_RING,
        tail = LOGO_TAIL,
    )
}

/// The code as a standalone SVG, `side` points square.
pub(super) fn qr_svg(grid: &QrGrid, side: f64, ink: u32) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}" viewBox="0 0 {n} {n}">{body}</svg>"#,
        n = grid.size,
        body = qr_body(grid, ink),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 15×15 grid, light but for `dark` (column, row) modules outside
    /// the finder corners.
    fn grid(dark: &[(usize, usize)]) -> QrGrid {
        let rows: Vec<String> = (0..15)
            .map(|y| {
                (0..15)
                    .map(|x| if dark.contains(&(x, y)) { '#' } else { '.' })
                    .collect()
            })
            .collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        QrGrid::from_rows(&rows)
    }

    #[test]
    fn lone_modules_are_round_and_neighbours_join() {
        assert_eq!(grid(&[(7, 7)]).path().matches("A0.5 0.5 0 0 1").count(), 4);
        // Side by side, each keeps the two corners away from the other.
        assert_eq!(
            grid(&[(7, 7), (8, 7)])
                .path()
                .matches("A0.5 0.5 0 0 1")
                .count(),
            4
        );
    }

    #[test]
    fn an_inner_corner_is_filled() {
        assert!(!grid(&[(7, 7), (8, 7)]).path().contains('L'));
        assert_eq!(
            grid(&[(7, 7), (8, 7), (7, 8)]).path().matches('L').count(),
            1
        );
    }

    #[test]
    fn a_link_encodes_into_a_square_grid() {
        let grid = QrGrid::encode("https://t.me/qiro").expect("encodes");
        assert!(grid.size >= 21);
        let svg = qr_svg(&grid, 202., 0x112233);
        assert!(svg.contains("fill=\"#112233\""));
    }

    #[test]
    fn the_middle_under_the_logo_is_left_light() {
        assert_eq!(blank_span(25), (10, 15));
        assert_eq!(blank_span(29), (11, 18));
        let Some(grid) = QrGrid::encode("https://t.me/averystone") else {
            panic!("the link encodes");
        };
        let (from, till) = blank_span(grid.size);
        for y in from..till {
            for x in from..till {
                assert!(!grid.at(x as isize, y as isize));
            }
        }
    }
}
