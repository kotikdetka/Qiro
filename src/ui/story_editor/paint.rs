//! Paint mode's brushes (tdesktop `editor_paint.cpp`, `scene_item_canvas.cpp`,
//! `color_picker.cpp`): pen, arrow, marker, blur and eraser. A finished
//! stroke becomes a raster item (`LineItem`) cut to its own box; the stroke
//! in progress is drawn by the canvas as a path.
#![deny(clippy::indexing_slicing)]

use super::raster::{pixmap_to_rgba, rgba_to_pixmap, skia};
use image::RgbaImage;
use qiro::story_scene::{LineItem, Rect, Rgba, SceneFile};
use tiny_skia::{
    BlendMode, LineCap, LineJoin, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform,
};

/// The five tools, in the picker's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Brush {
    Pen,
    Arrow,
    Marker,
    Blur,
    Eraser,
}

impl Brush {
    pub(super) const ALL: [Brush; 5] = [
        Brush::Pen,
        Brush::Arrow,
        Brush::Marker,
        Brush::Blur,
        Brush::Eraser,
    ];

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|brush| *brush == self)
            .unwrap_or(0)
    }

    /// Blur and Eraser have no colour of their own.
    pub(super) fn colored(self) -> bool {
        matches!(self, Brush::Pen | Brush::Arrow | Brush::Marker)
    }

    /// How much wider than the brush size the tool paints.
    fn width_factor(self) -> f32 {
        match self {
            Brush::Marker => 2.5,
            Brush::Blur => 3.0,
            Brush::Pen | Brush::Arrow | Brush::Eraser => 1.0,
        }
    }
}

/// tdesktop's ten swatches.
pub(super) const PALETTE: [Rgba; 10] = [
    Rgba::rgb(0, 0, 0),
    Rgba::rgb(255, 255, 255),
    Rgba::rgb(234, 39, 57),
    Rgba::rgb(252, 150, 77),
    Rgba::rgb(252, 222, 101),
    Rgba::rgb(128, 200, 100),
    Rgba::rgb(73, 197, 237),
    Rgba::rgb(48, 81, 227),
    Rgba::rgb(219, 58, 210),
    Rgba::rgb(255, 114, 169),
];

pub(super) const MIN_SIZE_RATIO: f32 = 0.1;
const DEFAULT_SIZE_RATIO: f32 = 0.9;
/// Canvas pixels per brush pixel: tdesktop's 1..25 px brush is measured on
/// a story shown at about half size.
const CANVAS_PER_BRUSH_PX: f32 = 2.0;
const MARKER_OPACITY: f32 = 0.35;
const BLUR_RADIUS: u32 = 20;
const ARROW_HEAD_DEGREES: f32 = 26.0;
/// Points closer than this are dropped; gaps wider are filled in.
const MIN_POINT_DISTANCE: f32 = 2.0;
const MAX_POINT_GAP: f32 = 15.0;

/// Each tool's colour and size, kept when switching tools.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Brushes {
    pub(super) tool: Brush,
    colors: [Rgba; 5],
    sizes: [f32; 5],
}

impl Default for Brushes {
    fn default() -> Self {
        Self {
            tool: Brush::Pen,
            colors: [
                Rgba::rgb(234, 39, 57),
                Rgba::rgb(252, 150, 77),
                Rgba::rgb(252, 222, 101),
                Rgba::BLACK,
                Rgba::BLACK,
            ],
            sizes: [DEFAULT_SIZE_RATIO; 5],
        }
    }
}

impl Brushes {
    pub(super) fn color(&self) -> Rgba {
        self.colors
            .get(self.tool.index())
            .copied()
            .unwrap_or(Rgba::WHITE)
    }

    pub(super) fn set_color(&mut self, color: Rgba) {
        if self.tool.colored()
            && let Some(slot) = self.colors.get_mut(self.tool.index())
        {
            *slot = color;
        }
    }

    pub(super) fn size_ratio(&self) -> f32 {
        self.sizes
            .get(self.tool.index())
            .copied()
            .unwrap_or(DEFAULT_SIZE_RATIO)
    }

    pub(super) fn set_size_ratio(&mut self, ratio: f32) {
        if let Some(slot) = self.sizes.get_mut(self.tool.index()) {
            *slot = ratio.clamp(MIN_SIZE_RATIO, 1.0);
        }
    }

    /// The brush size in canvas pixels (`1 + 24 x ratio` screen pixels).
    pub(super) fn base_width(&self) -> f32 {
        (1.0 + 24.0 * self.size_ratio()) * CANVAS_PER_BRUSH_PX
    }

    /// The width the tool paints with.
    pub(super) fn paint_width(&self) -> f32 {
        self.base_width() * self.tool.width_factor()
    }
}

/// A stroke being drawn: the tool it was started with, and its points in
/// canvas pixels.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LiveStroke {
    pub(super) tool: Brush,
    pub(super) color: Rgba,
    pub(super) width: f32,
    pub(super) base_width: f32,
    pub(super) points: Vec<(f32, f32)>,
}

impl LiveStroke {
    pub(super) fn start(brushes: &Brushes, at: (f32, f32)) -> Self {
        Self {
            tool: brushes.tool,
            color: brushes.color(),
            width: brushes.paint_width(),
            base_width: brushes.base_width(),
            points: vec![at],
        }
    }

    /// Add a point: close ones are dropped, far ones are joined by a
    /// straight run of points.
    pub(super) fn push(&mut self, at: (f32, f32)) {
        let Some(&(lx, ly)) = self.points.last() else {
            self.points.push(at);
            return;
        };
        let distance = (at.0 - lx).hypot(at.1 - ly);
        if distance < MIN_POINT_DISTANCE {
            return;
        }
        let steps = (distance / MAX_POINT_GAP).ceil() as usize;
        for step in 1..steps {
            let t = step as f32 / steps as f32;
            self.points
                .push((lx + (at.0 - lx) * t, ly + (at.1 - ly) * t));
        }
        self.points.push(at);
    }

    /// The colour the stroke shows in while drawn.
    pub(super) fn preview_color(&self) -> Rgba {
        match self.tool {
            Brush::Marker => self.color.with_alpha((255.0 * MARKER_OPACITY) as u8),
            Brush::Blur | Brush::Eraser => Rgba::BLACK.with_alpha(64),
            Brush::Pen | Brush::Arrow => self.color,
        }
    }

    /// The points smoothed twice (`p = p/2 + (prev + next)/4`).
    pub(super) fn smoothed(&self) -> Vec<(f32, f32)> {
        let mut points = self.points.clone();
        for _ in 0..2 {
            let source = points.clone();
            for index in 1..source.len().saturating_sub(1) {
                if let (Some(prev), Some(here), Some(next), Some(slot)) = (
                    source.get(index - 1),
                    source.get(index),
                    source.get(index + 1),
                    points.get_mut(index),
                ) {
                    *slot = (
                        0.5 * here.0 + 0.25 * (prev.0 + next.0),
                        0.5 * here.1 + 0.25 * (prev.1 + next.1),
                    );
                }
            }
        }
        points
    }

    /// The arrowhead's two barbs, from the tip back along the stroke.
    fn arrow_barbs(&self, points: &[(f32, f32)]) -> Option<[(f32, f32); 3]> {
        let &tip = points.last()?;
        let reach = self.base_width * 1.5;
        let from = points
            .iter()
            .rev()
            .find(|point| (point.0 - tip.0).hypot(point.1 - tip.1) >= reach)?;
        let angle = (tip.1 - from.1).atan2(tip.0 - from.0);
        let length = self.base_width * 2.5;
        let spread = ARROW_HEAD_DEGREES.to_radians();
        let barb = |offset: f32| {
            (
                tip.0 - length * (angle + offset).cos(),
                tip.1 - length * (angle + offset).sin(),
            )
        };
        Some([barb(-spread), tip, barb(spread)])
    }

    /// The stroke's path: midpoint quadratics through the smoothed points,
    /// plus the arrowhead.
    pub(super) fn path(&self) -> Option<tiny_skia::Path> {
        let points = self.smoothed();
        let mut path = PathBuilder::new();
        let mut iter = points.iter();
        let first = iter.next()?;
        path.move_to(first.0, first.1);
        if points.len() == 1 {
            path.line_to(first.0 + 0.1, first.1);
        }
        let mut previous = *first;
        for point in iter {
            let mid = ((previous.0 + point.0) / 2.0, (previous.1 + point.1) / 2.0);
            path.quad_to(previous.0, previous.1, mid.0, mid.1);
            previous = *point;
        }
        path.line_to(previous.0, previous.1);
        if self.tool == Brush::Arrow
            && let Some([a, tip, b]) = self.arrow_barbs(&points)
        {
            path.move_to(a.0, a.1);
            path.line_to(tip.0, tip.1);
            path.line_to(b.0, b.1);
        }
        path.finish()
    }

    /// The stroke's box on the canvas, its width and the arrowhead
    /// included.
    pub(super) fn bounds(&self) -> Option<Rect> {
        let margin = self.width / 2.0 + self.base_width * 3.0 + 2.0;
        let (mut left, mut top) = (f32::MAX, f32::MAX);
        let (mut right, mut bottom) = (f32::MIN, f32::MIN);
        for (x, y) in &self.points {
            left = left.min(*x);
            top = top.min(*y);
            right = right.max(*x);
            bottom = bottom.max(*y);
        }
        (left <= right).then(|| Rect {
            x: f64::from((left - margin).floor()),
            y: f64::from((top - margin).floor()),
            w: f64::from((right - left + 2.0 * margin).ceil()),
            h: f64::from((bottom - top + 2.0 * margin).ceil()),
        })
    }

    /// The stroke as opaque coverage over `bounds`.
    fn mask_pixmap(&self, bounds: Rect) -> Option<Pixmap> {
        let mut pixmap = Pixmap::new(bounds.w as u32, bounds.h as u32)?;
        let mut paint = Paint::default();
        paint.set_color(skia(self.color.with_alpha(255)));
        paint.anti_alias = true;
        let stroke = Stroke {
            width: self.width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let path = self.path()?;
        let at = Transform::from_translate(-bounds.x as f32, -bounds.y as f32);
        pixmap.stroke_path(&path, &paint, &stroke, at, None);
        Some(pixmap)
    }

    /// A pen, arrow or marker stroke as the pixels of a new stroke item.
    pub(super) fn paint_raster(&self) -> Option<(Rect, RgbaImage)> {
        let bounds = self.bounds()?;
        let mut pixmap = self.mask_pixmap(bounds)?;
        if self.tool == Brush::Marker {
            let mut faded = Pixmap::new(pixmap.width(), pixmap.height())?;
            faded.draw_pixmap(
                0,
                0,
                pixmap.as_ref(),
                &PixmapPaint {
                    opacity: MARKER_OPACITY,
                    ..PixmapPaint::default()
                },
                Transform::identity(),
                None,
            );
            pixmap = faded;
        }
        Some((bounds, pixmap_to_rgba(&pixmap)?))
    }

    /// A blur stroke: `under` (the canvas as it shows, full size) blurred
    /// and cut to the stroke.
    pub(super) fn blur_raster(&self, under: &Pixmap) -> Option<(Rect, RgbaImage)> {
        let bounds = self.bounds()?;
        let pad = BLUR_RADIUS as f64;
        let wide = Rect {
            x: bounds.x - pad,
            y: bounds.y - pad,
            w: bounds.w + 2.0 * pad,
            h: bounds.h + 2.0 * pad,
        };
        let mut region = Pixmap::new(wide.w as u32, wide.h as u32)?;
        region.draw_pixmap(
            -(wide.x as i32),
            -(wide.y as i32),
            under.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        let mut blurred = pixmap_to_rgba(&region)?;
        box_blur(&mut blurred, BLUR_RADIUS / 2);
        box_blur(&mut blurred, BLUR_RADIUS / 2);
        box_blur(&mut blurred, BLUR_RADIUS / 2);
        let blurred = rgba_to_pixmap(&blurred)?;
        let coverage = self.mask_pixmap(bounds)?;
        let mask = Mask::from_pixmap(coverage.as_ref(), tiny_skia::MaskType::Alpha);
        let mut out = Pixmap::new(bounds.w as u32, bounds.h as u32)?;
        out.draw_pixmap(
            -(pad as i32),
            -(pad as i32),
            blurred.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            Some(&mask),
        );
        Some((bounds, pixmap_to_rgba(&out)?))
    }

    /// An eraser stroke cut out of one stroke item's pixels; `None` when it
    /// misses them.
    pub(super) fn erase(&self, line: &LineItem, pixels: &RgbaImage) -> Option<RgbaImage> {
        let bounds = self.bounds()?;
        let line_box = Rect {
            x: line.left,
            y: line.top,
            w: f64::from(line.width),
            h: f64::from(line.height),
        };
        let overlaps = bounds.x < line_box.x + line_box.w
            && line_box.x < bounds.x + bounds.w
            && bounds.y < line_box.y + line_box.h
            && line_box.y < bounds.y + bounds.h;
        if !overlaps {
            return None;
        }
        let mut target = rgba_to_pixmap(pixels)?;
        let mut paint = Paint::default();
        paint.set_color(tiny_skia::Color::BLACK);
        paint.anti_alias = true;
        paint.blend_mode = BlendMode::DestinationOut;
        let stroke = Stroke {
            width: self.width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let path = self.path()?;
        let at = Transform::from_translate(-line.left as f32, -line.top as f32);
        target.stroke_path(&path, &paint, &stroke, at, None);
        pixmap_to_rgba(&target)
    }
}

/// One box blur pass of `radius`, horizontal then vertical.
fn box_blur(image: &mut RgbaImage, radius: u32) {
    let (width, height) = image.dimensions();
    if radius == 0 || width == 0 || height == 0 {
        return;
    }
    let r = radius as i64;
    let span = (2 * r + 1) as u32;
    for horizontal in [true, false] {
        let source = image.clone();
        let (outer, inner) = if horizontal {
            (height, width)
        } else {
            (width, height)
        };
        for o in 0..outer {
            let at = |i: i64| -> [u32; 4] {
                let i = i.clamp(0, i64::from(inner) - 1) as u32;
                let (x, y) = if horizontal { (i, o) } else { (o, i) };
                let pixel = source.get_pixel(x, y).0;
                // Weight colour by alpha so clear pixels do not darken.
                let a = u32::from(pixel[3]);
                [
                    u32::from(pixel[0]) * a,
                    u32::from(pixel[1]) * a,
                    u32::from(pixel[2]) * a,
                    a,
                ]
            };
            let mut sum = [0u32; 4];
            for i in -r..=r {
                let value = at(i);
                for c in 0..4 {
                    if let (Some(total), Some(add)) = (sum.get_mut(c), value.get(c)) {
                        *total += add;
                    }
                }
            }
            for i in 0..i64::from(inner) {
                let [r_sum, g_sum, b_sum, a_sum] = sum;
                let alpha = a_sum / span;
                let color =
                    |channel: u32| channel.checked_div(a_sum).map_or(0, |v| v.min(255) as u8);
                let (x, y) = if horizontal {
                    (i as u32, o)
                } else {
                    (o, i as u32)
                };
                image.put_pixel(
                    x,
                    y,
                    image::Rgba([color(r_sum), color(g_sum), color(b_sum), alpha as u8]),
                );
                let out = at(i - r);
                let incoming = at(i + r + 1);
                for c in 0..4 {
                    if let (Some(total), Some(sub), Some(add)) =
                        (sum.get_mut(c), out.get(c), incoming.get(c))
                    {
                        *total = *total - sub + add;
                    }
                }
            }
        }
    }
}

/// A file name for pixels made in this editor: unique within the run.
pub(super) fn new_scene_file(dir: &std::path::Path, stem: &str) -> SceneFile {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    SceneFile(
        dir.join(format!("{stem}-{number}.png"))
            .to_string_lossy()
            .into_owned(),
    )
}
