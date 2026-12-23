//! The code's modules as one SVG path, rounded like tdesktop's lib_qr:
//! a module's outer corner is round where neither side neighbour is dark,
//! an inner corner between two dark neighbours is filled in, and the three
//! finder patterns are rounded squares. Shared by the box and the saved
//! card image.
#![deny(clippy::indexing_slicing)]

use std::fmt::Write as _;

/// The module grid of an encoded link.
pub(in crate::ui) struct QrGrid {
    pub(in crate::ui) size: usize,
    dark: Vec<bool>,
}

const FINDER: usize = 7;
const ROUND: f64 = 0.5;

impl QrGrid {
    /// `link` encoded at error correction M, the middle square under the
    /// logo left light (about 4 % of the modules, as Qiro clears it).
    pub(in crate::ui) fn encode(link: &str) -> Option<QrGrid> {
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

    /// Whether the module at `(x, y)` is drawn.
    pub(in crate::ui) fn dark(&self, x: usize, y: usize) -> bool {
        self.at(x as isize, y as isize)
    }

    pub(in crate::ui) fn in_finder(&self, x: usize, y: usize) -> bool {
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

/// Telegram's plane in a 1000-unit box as wide as the disc.
macro_rules! plane {
    () => {
        "M226.328419,494.722069 C372.088573,431.216685 469.284839,389.350049 517.917216,369.122161 C656.772535,311.36743 685.625481,301.334815 704.431427,301.003532 C708.567621,300.93067 717.815839,301.955743 723.806446,306.816707 C728.864797,310.92121 730.256552,316.46581 730.922551,320.357329 C731.588551,324.248848 732.417879,333.113828 731.758626,340.040666 C724.234007,419.102486 691.675104,610.964674 675.110982,699.515267 C668.10208,736.984342 654.301336,749.547532 640.940618,750.777006 C611.904684,753.448938 589.856115,731.588035 561.733393,713.153237 C517.726886,684.306416 492.866009,666.349181 450.150074,638.200013 C400.78442,605.66878 432.786119,587.789048 460.919462,558.568563 C468.282091,550.921423 596.21508,434.556479 598.691227,424.000355 C599.00091,422.680135 599.288312,417.758981 596.36474,415.160431 C593.441168,412.561881 589.126229,413.450484 586.012448,414.157198 C581.598758,415.158943 511.297793,461.625274 375.109553,553.556189 C355.154858,567.258623 337.080515,573.934908 320.886524,573.585046 C303.033948,573.199351 268.692754,563.490928 243.163606,555.192408 C211.851067,545.013936 186.964484,539.632504 189.131547,522.346309 C190.260287,513.342589 202.659244,504.134509 226.328419,494.722069 Z"
    };
}
/// The plane alone, for the live card, which rolls it.
pub(super) const PLANE_SVG: &str = concat!(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000"><path fill="white" d=""#,
    plane!(),
    r#""/></svg>"#
);
const PLANE_BOX: f64 = 1000.;
/// The disc over the code's middle, over the code's side (tdesktop
/// `kLogoRatio`).
pub(super) const LOGO: f64 = 0.175;

/// The rows (and columns) `from..till` left light under the logo: a
/// quarter of the side, odd or even as the side is, so it sits centred.
fn blank_span(size: usize) -> (usize, usize) {
    let quarter = size / 4;
    let side = quarter - (size - quarter) % 2;
    let from = (size - side) / 2;
    (from, from + side)
}

fn modules(grid: &QrGrid, ink: u32) -> String {
    format!(
        r##"<path fill="#{ink:06X}" fill-rule="nonzero" d="{}"/>"##,
        grid.path()
    )
}

/// The code in `ink` in module units, with the white plane on an ink disc
/// in the middle.
pub(super) fn qr_body(grid: &QrGrid, ink: u32) -> String {
    let middle = grid.size as f64 / 2.;
    let radius = grid.size as f64 * LOGO / 2.;
    format!(
        r##"{modules}<circle cx="{middle}" cy="{middle}" r="{radius}" fill="#{ink:06X}"/><path transform="translate({corner} {corner}) scale({scale})" fill="#FFFFFF" d="{plane}"/>"##,
        modules = modules(grid, ink),
        corner = middle - radius,
        scale = 2. * radius / PLANE_BOX,
        plane = plane!(),
    )
}

/// The modules as a standalone SVG, `side` points square. The live card
/// draws the disc and the plane itself.
pub(super) fn qr_svg(grid: &QrGrid, side: f64, ink: u32) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}" viewBox="0 0 {n} {n}">{body}</svg>"#,
        n = grid.size,
        body = modules(grid, ink),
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
