//! Where things are on the canvas: hit tests on turned items, the two
//! handles, what a handle drag does, the size limits and the snap guides
//! (tdesktop `scene_item_base.cpp`, `scene.cpp` sticky guides). All numbers
//! are canvas pixels; the caller converts screen distances (the handle
//! size, the snap trigger) with the current zoom.
#![deny(clippy::indexing_slicing)]

use super::Canvas;
use super::item::Placement;

/// Smallest item side, as a share of the canvas's long side.
pub const MIN_SIZE_RATIO: f64 = 0.05;
/// Largest item, as a share of the canvas's long side; pictures can grow
/// to four times that.
pub const MAX_SIZE_RATIO: f64 = 1.0;
pub const MAX_IMAGE_SIZE_RATIO: f64 = 4.0;
/// Shift-drag on a handle turns in steps of this many degrees.
pub const SNAP_ANGLE: f64 = 45.0;
/// Guide lines per axis: the edges, the quarters and the middle.
const STICKY_LINES: usize = 5;

fn long_side(canvas: Canvas) -> f64 {
    canvas.w.max(canvas.h)
}

/// Item widths a resize may reach, before `scale`.
pub fn width_limits(canvas: Canvas, max_ratio: f64) -> (f64, f64) {
    let min = (long_side(canvas) * MIN_SIZE_RATIO).trunc().max(1.0);
    let max = (long_side(canvas) * max_ratio).trunc().max(1.0);
    (min, max)
}

/// A point turned into the item's own frame: its centre at the origin,
/// unturned, unscaled by nothing (canvas pixels).
pub fn to_local(p: &Placement, x: f64, y: f64) -> (f64, f64) {
    let (sin, cos) = (-p.rotation.to_radians()).sin_cos();
    let (dx, dy) = (x - p.x, y - p.y);
    (dx * cos - dy * sin, dx * sin + dy * cos)
}

/// A point of the item's own frame back on the canvas.
pub fn to_canvas(p: &Placement, lx: f64, ly: f64) -> (f64, f64) {
    let (sin, cos) = p.rotation.to_radians().sin_cos();
    (p.x + lx * cos - ly * sin, p.y + lx * sin + ly * cos)
}

/// The item's four corners on the canvas, clockwise from top-left.
pub fn corners(p: &Placement) -> [(f64, f64); 4] {
    let (w, h) = p.size();
    let (hw, hh) = (w / 2.0, h / 2.0);
    [
        to_canvas(p, -hw, -hh),
        to_canvas(p, hw, -hh),
        to_canvas(p, hw, hh),
        to_canvas(p, -hw, hh),
    ]
}

/// The axis-aligned box around the turned item.
pub fn bounding_box(p: &Placement) -> super::Rect {
    let points = corners(p);
    let (mut left, mut top) = (f64::MAX, f64::MAX);
    let (mut right, mut bottom) = (f64::MIN, f64::MIN);
    for (x, y) in points {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    super::Rect {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    }
}

/// The point is on the item, `margin` around it included.
pub fn contains(p: &Placement, x: f64, y: f64, margin: f64) -> bool {
    let (lx, ly) = to_local(p, x, y);
    let (w, h) = p.size();
    lx.abs() <= w / 2.0 + margin && ly.abs() <= h / 2.0 + margin
}

/// tdesktop's two round handles, at the left and right middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Left,
    Right,
}

pub fn handle_center(p: &Placement, handle: Handle) -> (f64, f64) {
    let (w, _) = p.size();
    let side = match handle {
        Handle::Left => -1.0,
        Handle::Right => 1.0,
    };
    to_canvas(p, side * w / 2.0, 0.0)
}

/// The handle under the point, within `radius`.
pub fn handle_at(p: &Placement, x: f64, y: f64, radius: f64) -> Option<Handle> {
    [Handle::Right, Handle::Left].into_iter().find(|handle| {
        let (hx, hy) = handle_center(p, *handle);
        (hx - x).hypot(hy - y) <= radius
    })
}

/// How a handle drag changes the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleDrag {
    /// Resize and turn together (no modifier).
    ResizeRotate,
    /// Shift: turn only, in 45 degree steps.
    RotateSnapped,
}

/// The item after dragging `handle` to the pointer.
pub fn drag_handle(
    canvas: Canvas,
    start: &Placement,
    handle: Handle,
    x: f64,
    y: f64,
    drag: HandleDrag,
    max_ratio: f64,
) -> Placement {
    let (dx, dy) = (x - start.x, y - start.y);
    let mut angle = dy.atan2(dx).to_degrees();
    if handle == Handle::Left {
        angle += 180.0;
    }
    let angle = normalize_degrees(angle);
    let mut next = *start;
    match drag {
        HandleDrag::ResizeRotate => {
            let (min, max) = width_limits(canvas, max_ratio);
            let scale = if start.scale > 0.0 { start.scale } else { 1.0 };
            next.width = (2.0 * dx.hypot(dy) / scale).clamp(min, max);
            next.rotation = angle;
        }
        HandleDrag::RotateSnapped => {
            next.rotation = normalize_degrees((angle / SNAP_ANGLE).round() * SNAP_ANGLE);
        }
    }
    next
}

/// Degrees in -180..180.
pub fn normalize_degrees(angle: f64) -> f64 {
    let wrapped = angle.rem_euclid(360.0);
    if wrapped > 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    }
}

/// A snap guide to draw while the item rests on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Guide {
    /// A vertical line at this x.
    Vertical(f64),
    /// A horizontal line at this y.
    Horizontal(f64),
}

/// The guide lines along one axis of `length`, in priority order: the
/// middle, the edges, then the quarters.
fn lines(length: f64) -> [f64; STICKY_LINES] {
    [length / 2.0, 0.0, length, length / 4.0, length * 3.0 / 4.0]
}

/// The offset that puts the nearest anchor of `start..start+size` on a
/// line, centre anchor first; `None` past `trigger`.
fn snap_axis(start: f64, size: f64, length: f64, trigger: f64) -> Option<(f64, f64)> {
    let anchors = [start + size / 2.0, start, start + size];
    for anchor in anchors {
        for line in lines(length) {
            if (line - anchor).abs() <= trigger {
                return Some((line - anchor, line));
            }
        }
    }
    None
}

/// Shift-drag: move the item so its box's centre or an edge rests on a
/// guide within `trigger` pixels, per axis.
pub fn snap(canvas: Canvas, p: &Placement, trigger: f64) -> (Placement, Vec<Guide>) {
    let bounds = bounding_box(p);
    let mut next = *p;
    let mut guides = Vec::new();
    if let Some((shift, line)) = snap_axis(bounds.x, bounds.w, canvas.w, trigger) {
        next.x += shift;
        guides.push(Guide::Vertical(line));
    }
    if let Some((shift, line)) = snap_axis(bounds.y, bounds.h, canvas.h, trigger) {
        next.y += shift;
        guides.push(Guide::Horizontal(line));
    }
    (next, guides)
}

/// Keep a moved item reachable: its centre stays on the canvas.
pub fn clamp_center(canvas: Canvas, p: &mut Placement) {
    p.x = p.x.clamp(0.0, canvas.w);
    p.y = p.y.clamp(0.0, canvas.h);
}

/// A new sticker's or picture's width: half the canvas's short side
/// (`itemBaseData`).
pub fn default_item_width(canvas: Canvas) -> f64 {
    canvas.w.min(canvas.h) / 2.0
}

/// A picture's starting width for its `aspect` (height over width):
/// half the canvas, fitted inside it (`mediaItemData`).
pub fn media_item_width(canvas: Canvas, aspect: f64) -> f64 {
    let width = if aspect < 1.0 {
        (canvas.w / 2.0).floor()
    } else {
        (canvas.h / 2.0).floor() / aspect.max(f64::EPSILON)
    };
    width.min(canvas.w).min(canvas.h / aspect.max(f64::EPSILON))
}

/// The photo fitted on the canvas (`CanvasPlacement`): as large as fits,
/// centred.
pub fn fitted_media_rect(canvas: Canvas, width: f64, height: f64) -> super::Rect {
    if width <= 0.0 || height <= 0.0 {
        return super::Rect {
            x: 0.0,
            y: 0.0,
            w: canvas.w,
            h: canvas.h,
        };
    }
    let scale = (canvas.w / width).min(canvas.h / height);
    let (w, h) = (width * scale, height * scale);
    super::Rect {
        x: (canvas.w - w) / 2.0,
        y: (canvas.h - h) / 2.0,
        w,
        h,
    }
}

/// Transform-mode zoom limits for the photo, relative to its fit.
pub const MEDIA_ZOOM_MIN: f64 = 0.5;
pub const MEDIA_ZOOM_MAX: f64 = 4.0;

/// Pan the photo: its centre stays on the canvas.
pub fn pan_media(canvas: Canvas, rect: super::Rect, dx: f64, dy: f64) -> super::Rect {
    let cx = (rect.x + rect.w / 2.0 + dx).clamp(0.0, canvas.w);
    let cy = (rect.y + rect.h / 2.0 + dy).clamp(0.0, canvas.h);
    super::Rect {
        x: cx - rect.w / 2.0,
        y: cy - rect.h / 2.0,
        ..rect
    }
}

/// Zoom the photo by `factor` around the canvas point `(ax, ay)`, within
/// 0.5..4 of `fitted`'s width.
pub fn zoom_media(
    canvas: Canvas,
    rect: super::Rect,
    fitted: super::Rect,
    factor: f64,
    ax: f64,
    ay: f64,
) -> super::Rect {
    let min = fitted.w * MEDIA_ZOOM_MIN;
    let max = fitted.w * MEDIA_ZOOM_MAX;
    let w = (rect.w * factor).clamp(min, max);
    let applied = if rect.w > 0.0 { w / rect.w } else { 1.0 };
    let h = rect.h * applied;
    let x = ax - (ax - rect.x) * applied;
    let y = ay - (ay - rect.y) * applied;
    pan_media(canvas, super::Rect { x, y, w, h }, 0.0, 0.0)
}
