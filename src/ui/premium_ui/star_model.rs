//! The 3D star of the Stars and Premium covers, carried over from
//! Telegram Desktop through mokaGram (GPL-3.0-or-later, see
//! THIRD_PARTY.md): the mesh `art/premium/star.obj`, the border texture
//! `star_texture.svg`, the `flecks.png` normal map, the camera of
//! `premium_star_renderer.cpp` and both branches of
//! `shaders/premium_star.frag`. GPUI has no 3D pipeline, so the star is
//! drawn here in software: four depth samples a pixel, shaded once per
//! triangle a pixel shows, the way the GPU's MSAA would.
#![deny(clippy::indexing_slicing)]

use std::sync::OnceLock;

const OBJ: &str = include_str!("../../../assets/premium/star.obj");
const FLECKS: &[u8] = include_bytes!("../../../assets/premium/flecks.png");
/// `kBorderTextureSize`.
const BORDER_SIZE: u32 = 240;
/// `kFieldOfView`, `kCameraDistance`.
const FIELD_OF_VIEW: f32 = 53.13;
const CAMERA: f32 = 100.;
/// `kSpec1`, `kSpec2`, `kDiffuse`, `kNormalSpec`.
const SPEC1: f32 = 2.;
const SPEC2: f32 = 0.13;
const DIFFUSE: f32 = 0.8;
const NORMAL_SPEC: f32 = 0.2;
/// The four sample spots of a pixel (the usual rotated grid).
const SAMPLES: [(f32, f32); 4] = [
    (0.375, 0.125),
    (0.875, 0.375),
    (0.125, 0.625),
    (0.625, 0.875),
];

type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn normalize(a: V3) -> V3 {
    let len = dot(a, a).sqrt();
    if len > 0. { scale(a, 1. / len) } else { a }
}
fn mix(a: V3, b: V3, t: f32) -> V3 {
    add(a, scale(sub(b, a), t))
}
fn mixf(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// GLSL `reflect`.
fn reflect(i: V3, n: V3) -> V3 {
    sub(i, scale(n, 2. * dot(n, i)))
}

#[derive(Clone, Copy, Default)]
struct Vertex {
    pos: V3,
    normal: V3,
    uv: [f32; 2],
}

/// A texture sampled with linear filtering.
struct Texture {
    side: usize,
    texels: Vec<V3>,
    repeat: bool,
}

impl Texture {
    fn texel(&self, x: i64, y: i64) -> V3 {
        let side = self.side as i64;
        let (x, y) = if self.repeat {
            (x.rem_euclid(side), y.rem_euclid(side))
        } else {
            (x.clamp(0, side - 1), y.clamp(0, side - 1))
        };
        self.texels
            .get((y * side + x) as usize)
            .copied()
            .unwrap_or_default()
    }

    fn sample(&self, uv: [f32; 2]) -> V3 {
        let side = self.side as f32;
        let (x, y) = (uv[0] * side - 0.5, uv[1] * side - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let top = mix(self.texel(x0, y0), self.texel(x0 + 1, y0), fx);
        let bottom = mix(self.texel(x0, y0 + 1), self.texel(x0 + 1, y0 + 1), fx);
        mix(top, bottom, fy)
    }
}

pub(super) struct Model {
    triangles: Vec<[Vertex; 3]>,
    border: Texture,
    flecks: Texture,
}

/// The star, read once.
pub(super) fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    MODEL
        .get_or_init(|| {
            Some(Model {
                triangles: parse_obj(OBJ),
                border: border_texture()?,
                flecks: flecks_texture()?,
            })
        })
        .as_ref()
}

fn floats<const N: usize>(parts: std::str::SplitWhitespace<'_>) -> [f32; N] {
    let mut out = [0.; N];
    for (slot, part) in out.iter_mut().zip(parts) {
        *slot = part.parse().unwrap_or(0.);
    }
    out
}

/// The faces of an OBJ, with V flipped as `LoadObject3dMesh` does.
fn parse_obj(text: &str) -> Vec<[Vertex; 3]> {
    let (mut positions, mut uvs, mut normals) = (Vec::new(), Vec::new(), Vec::new());
    let mut triangles = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("v") => positions.push(floats::<3>(parts)),
            Some("vt") => uvs.push(floats::<2>(parts)),
            Some("vn") => normals.push(floats::<3>(parts)),
            Some("f") => {
                let corners: Vec<Vertex> = parts
                    .filter_map(|corner| {
                        let mut ids = corner.split('/').map(|id| id.parse::<usize>().ok());
                        let pos = *positions.get(ids.next()??.checked_sub(1)?)?;
                        let uv: Option<&[f32; 2]> = ids
                            .next()
                            .flatten()
                            .and_then(|i| uvs.get(i.checked_sub(1)?));
                        let normal = *normals.get(ids.next()??.checked_sub(1)?)?;
                        let uv = uv.map_or([0., 0.], |uv| [uv[0], 1. - uv[1]]);
                        Some(Vertex { pos, normal, uv })
                    })
                    .collect();
                if let Some((&first, rest)) = corners.split_first() {
                    for pair in rest.windows(2) {
                        if let [b, c] = pair {
                            triangles.push([first, *b, *c]);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    triangles
}

/// `star_texture.svg` at 240×240: white where the face catches the light.
#[allow(clippy::excessive_precision)] // path numbers copied from the SVG as they are
fn border_texture() -> Option<Texture> {
    use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
    let mut path = PathBuilder::new();
    path.move_to(242.441216, 1023.96673);
    path.cubic_to(
        484.760949, 868.195472, 619.565351, 780.153383, 646.854423, 759.840461,
    );
    path.cubic_to(
        738.267847, 691.795866, 863.983039, 585.091695, 1024., 439.727947,
    );
    path.line_to(1024., 363.976818);
    path.cubic_to(
        810.351061, 332.876819, 639.684394, 317.32682, 512., 317.32682,
    );
    path.cubic_to(
        384.315606, 317.32682, 213.648939, 332.876819, 0., 363.976818,
    );
    path.line_to(0., 1023.96673);
    path.close();
    let path = path.finish()?;
    let mut pixmap = Pixmap::new(BORDER_SIZE, BORDER_SIZE)?;
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    let k = BORDER_SIZE as f32 / 1024.;
    pixmap.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::from_scale(k, k),
        None,
    );
    let texels = pixmap
        .pixels()
        .iter()
        .map(|p| {
            let a = p.alpha() as f32 / 255.;
            [a, a, a]
        })
        .collect();
    Some(Texture {
        side: BORDER_SIZE as usize,
        texels,
        repeat: false,
    })
}

fn flecks_texture() -> Option<Texture> {
    let image = image::load_from_memory(FLECKS).ok()?.to_rgb8();
    let side = image.width() as usize;
    if side == 0 || image.height() as usize != side {
        return None;
    }
    let texels = image
        .pixels()
        .map(|p| {
            [
                p.0[0] as f32 / 255.,
                p.0[1] as f32 / 255.,
                p.0[2] as f32 / 255.,
            ]
        })
        .collect();
    Some(Texture {
        side,
        texels,
        repeat: true,
    })
}

/// Where the star is turned to, in degrees and scene units.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Pose {
    pub yaw: f32,
    pub pitch: f32,
    pub bob: f32,
    pub shimmer: f32,
}

/// The two gradient colours and which shader branch draws them.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub grad1: u32,
    pub grad2: u32,
    pub golden: bool,
}

fn color(hex: u32) -> V3 {
    let c = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.;
    [c(16), c(8), c(0)]
}

/// The world rotation `rotate(-pitch, X) · rotate(-yaw, Y)` as rows.
fn rotation(pose: Pose) -> [V3; 3] {
    let (sy, cy) = (-pose.yaw).to_radians().sin_cos();
    let (sp, cp) = (-pose.pitch).to_radians().sin_cos();
    // Rx · Ry.
    [
        [cy, 0., sy],
        [sp * sy, cp, -sp * cy],
        [-cp * sy, sp, cp * cy],
    ]
}

fn rotate(rows: &[V3; 3], v: V3) -> V3 {
    [dot(rows[0], v), dot(rows[1], v), dot(rows[2], v)]
}

/// One corner on screen: pixel position and 1/w for perspective.
#[derive(Clone, Copy, Default)]
struct Projected {
    x: f32,
    y: f32,
    inv_w: f32,
}

struct Uniforms {
    rotation: [V3; 3],
    grad1: V3,
    grad2: V3,
    shimmer: f32,
    golden: bool,
}

/// GLSL `goldenSpec`.
fn golden_spec(light: V3, pos: V3, norm: V3, eye: V3, k: f32) -> f32 {
    let refl = reflect(scale(normalize(sub(light, pos)), -1.), norm);
    (k * dot(eye, refl).max(0.).powi(2)).clamp(0., 1.)
}

/// `goldenStar()`, premultiplied, alpha 1.
fn golden_star(model: &Model, u: &Uniforms, v: &Vertex) -> [f32; 4] {
    let pos = add(scale(v.pos, 1. / 100.), [0.5, 0.5, 0.5]);
    let spec_texture = model.border.sample(v.uv)[1] * v.normal[2].clamp(0., 1.);
    let gradient_mix = (((pos[0] - 1.).hypot(pos[1] - 1.)) - 0.05 * spec_texture).clamp(0., 1.);
    let mut color = mix(u.grad1, u.grad2, gradient_mix);
    let norm = normalize(rotate(&u.rotation, v.normal));
    let offset = 0.7 * u.shimmer;
    let flecks = model
        .flecks
        .sample([(v.uv[0] - offset) * 2., (v.uv[1] + offset) * 2.]);
    let flecks_normal = normalize([1. - flecks[0], 1. - flecks[1], 1. - flecks[2]]);
    let eye = normalize(scale(pos, -1.));
    let diffuse = dot(norm, normalize(sub([-3., -3., 20.], pos))).max(0.);
    let spec_at = |light: V3, k: f32| golden_spec(light, pos, norm, eye, k);
    let mut spec = 0.;
    spec += spec_texture * spec_at([-1., 0.7, 0.2], 2.) / 6.;
    spec += spec_texture * spec_at([8., 0.7, 0.5], 2.) / 6.;
    spec += spec_at([-3., -3., 0.5], 2.) / 4.;
    spec += spec_at([4., 3., 2.5], 1.5) / 6.;
    spec += spec_at([-33., 0.5, 30.], 2.) / 12.;
    spec = spec.clamp(0., 0.7);
    let lift = mixf(0.8, 1., spec_texture);
    spec += lift * spec_at([10., 0.5, 3.3], 2.) / 8.;
    spec += lift * spec_at([-10., 0.5, 3.7], 2.) / 8.;
    spec += lift * spec_at([0.5, 12., 1.5], 2.) / 8.;
    spec = spec.clamp(0., 0.9);
    color = mix([0., 0., 0.], color, 0.8 + 0.3 * diffuse);
    let spec_color = scale(u.grad1, mixf(1.8, 2., spec_texture));
    color = mix(color, spec_color, spec);
    let flecks_spec = spec_at([1.2, -0.2, 0.5], 2.);
    let shine = (flecks_spec * v.normal[2].abs() * flecks_normal[2]).clamp(0.2, 0.3) - 0.2;
    color = mix(color, spec_color, shine);
    [color[0], color[1], color[2], 1.]
}

/// The Premium branch of `premium_star.frag`, premultiplied.
fn premium_star(model: &Model, u: &Uniforms, v: &Vertex) -> [f32; 4] {
    let camera = [0., 0., 100.];
    let light2 = [-400., 400., 400.];
    let light4 = [0., 0., 100.];
    let light_normal = [100., -200., 400.];
    let normal_w = normalize(rotate(&u.rotation, v.normal));
    let flecks = model
        .flecks
        .sample([(v.uv[0] - u.shimmer) * 2., (v.uv[1] + u.shimmer) * 2.]);
    let texture_normal = normalize(sub(scale(flecks, 2.), [1., 1., 1.]));
    let final_normal = normalize(add(normal_w, texture_normal));
    let texture = model.border.sample(v.uv);
    let view = normalize(camera);
    let spec2 = dot(normal_w, normalize(add(view, light2)))
        .max(0.)
        .powi(128)
        * SPEC1;
    let spec3 = dot(normal_w, normalize(add(view, light4))).max(0.).powi(30) * SPEC2;
    let diffuse = dot(normal_w, view).max(1. - DIFFUSE);
    let mix_value = (v.uv[0] - 1.).hypot(v.uv[1]);
    let gradient = mix(u.grad1, u.grad2, mix_value);
    let normal_spec = dot(final_normal, normalize(add(view, light_normal)))
        .max(0.)
        .powi(128)
        * NORMAL_SPEC;
    let normal_spec2 = dot(final_normal, normalize(add(view, light2)))
        .max(0.)
        .powi(128)
        * NORMAL_SPEC;
    let lit = add(
        add(gradient, scale(texture, spec2 + spec3)),
        [normal_spec + normal_spec2; 3],
    );
    let alpha = diffuse.clamp(0., 1.);
    [lit[0] * alpha, lit[1] * alpha, lit[2] * alpha, alpha]
}

/// Draws the star filling a `width`×`height` pixel widget, as straight
/// alpha BGRA (what GPUI's images hold). `alpha` is the shown progress.
pub(super) fn render(
    model: &Model,
    width: u32,
    height: u32,
    pose: Pose,
    look: Look,
    alpha: f32,
) -> image::RgbaImage {
    let (w, h) = (width as usize, height as usize);
    let mut out = image::RgbaImage::new(width, height);
    if w == 0 || h == 0 {
        return out;
    }
    let rotation = rotation(pose);
    let focal = 1. / (FIELD_OF_VIEW.to_radians() / 2.).tan();
    let aspect = w as f32 / h as f32;
    let project = |p: V3| {
        let world = add(rotate(&rotation, p), [0., pose.bob, 0.]);
        let depth = (CAMERA - world[2]).max(1e-3);
        let inv_w = 1. / depth;
        Projected {
            x: (focal / aspect * world[0] * inv_w + 1.) / 2. * w as f32,
            y: (1. - focal * world[1] * inv_w) / 2. * h as f32,
            inv_w,
        }
    };
    let screen: Vec<[Projected; 3]> = model
        .triangles
        .iter()
        .map(|t| [project(t[0].pos), project(t[1].pos), project(t[2].pos)])
        .collect();

    // Depth pass: per sample, the nearest triangle.
    let samples = w * h * SAMPLES.len();
    let mut depth = vec![0f32; samples];
    let mut owner = vec![u32::MAX; samples];
    for (index, tri) in screen.iter().enumerate() {
        let [a, b, c] = *tri;
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area.abs() < 1e-6 {
            continue;
        }
        let min_x = a.x.min(b.x).min(c.x).floor().max(0.) as usize;
        let max_x = (a.x.max(b.x).max(c.x).ceil() as usize).min(w);
        let min_y = a.y.min(b.y).min(c.y).floor().max(0.) as usize;
        let max_y = (a.y.max(b.y).max(c.y).ceil() as usize).min(h);
        for py in min_y..max_y {
            for px in min_x..max_x {
                for (s, (ox, oy)) in SAMPLES.iter().enumerate() {
                    let (x, y) = (px as f32 + ox, py as f32 + oy);
                    let l0 = ((b.x - x) * (c.y - y) - (b.y - y) * (c.x - x)) / area;
                    let l1 = ((c.x - x) * (a.y - y) - (c.y - y) * (a.x - x)) / area;
                    let l2 = 1. - l0 - l1;
                    if l0 < 0. || l1 < 0. || l2 < 0. {
                        continue;
                    }
                    let z = l0 * a.inv_w + l1 * b.inv_w + l2 * c.inv_w;
                    let slot = (py * w + px) * SAMPLES.len() + s;
                    if let (Some(d), Some(o)) = (depth.get_mut(slot), owner.get_mut(slot))
                        && z > *d
                    {
                        *d = z;
                        *o = index as u32;
                    }
                }
            }
        }
    }

    // Shading pass: each triangle a pixel shows, once, at the pixel centre.
    let uniforms = Uniforms {
        rotation,
        grad1: color(look.grad1),
        grad2: color(look.grad2),
        shimmer: pose.shimmer,
        golden: look.golden,
    };
    for (pixel, rgba) in out.pixels_mut().enumerate() {
        let base = pixel * SAMPLES.len();
        let Some(owners) = owner.get(base..base + SAMPLES.len()) else {
            continue;
        };
        if owners.iter().all(|&o| o == u32::MAX) {
            continue;
        }
        let (x, y) = ((pixel % w) as f32 + 0.5, (pixel / w) as f32 + 0.5);
        let mut sum = [0f32; 4];
        for (i, &tri) in owners.iter().enumerate() {
            if tri == u32::MAX || owners.get(..i).is_some_and(|seen| seen.contains(&tri)) {
                continue;
            }
            let share = owners.iter().filter(|&&o| o == tri).count() as f32 / SAMPLES.len() as f32;
            let (Some(corners), Some(points)) =
                (model.triangles.get(tri as usize), screen.get(tri as usize))
            else {
                continue;
            };
            let shaded = shade(model, &uniforms, corners, points, x, y);
            for (total, value) in sum.iter_mut().zip(shaded) {
                *total += value.clamp(0., 1.) * share;
            }
        }
        let a = (sum[3] * alpha).clamp(0., 1.);
        if a <= 0. {
            continue;
        }
        // Straight alpha, BGRA.
        let un = |c: f32| ((c * alpha / a).clamp(0., 1.) * 255. + 0.5) as u8;
        *rgba = image::Rgba([un(sum[2]), un(sum[1]), un(sum[0]), (a * 255. + 0.5) as u8]);
    }
    out
}

/// The fragment shader at pixel (`x`, `y`) of one triangle, its
/// attributes interpolated with perspective.
fn shade(
    model: &Model,
    uniforms: &Uniforms,
    corners: &[Vertex; 3],
    points: &[Projected; 3],
    x: f32,
    y: f32,
) -> [f32; 4] {
    let [a, b, c] = *points;
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let l0 = (((b.x - x) * (c.y - y) - (b.y - y) * (c.x - x)) / area).max(0.);
    let l1 = (((c.x - x) * (a.y - y) - (c.y - y) * (a.x - x)) / area).max(0.);
    let l2 = (1. - l0 - l1).max(0.);
    let (w0, w1, w2) = (l0 * a.inv_w, l1 * b.inv_w, l2 * c.inv_w);
    let total = w0 + w1 + w2;
    if total <= 0. {
        return [0.; 4];
    }
    let (w0, w1, w2) = (w0 / total, w1 / total, w2 / total);
    let [va, vb, vc] = corners;
    let lerp3 = |p: V3, q: V3, r: V3| add(add(scale(p, w0), scale(q, w1)), scale(r, w2));
    let vertex = Vertex {
        pos: lerp3(va.pos, vb.pos, vc.pos),
        normal: lerp3(va.normal, vb.normal, vc.normal),
        uv: [
            va.uv[0] * w0 + vb.uv[0] * w1 + vc.uv[0] * w2,
            va.uv[1] * w0 + vb.uv[1] * w1 + vc.uv[1] * w2,
        ],
    };
    if uniforms.golden {
        golden_star(model, uniforms, &vertex)
    } else {
        premium_star(model, uniforms, &vertex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_mesh_and_textures_load() {
        let model = model().expect("the star assets load");
        assert_eq!(model.triangles.len(), 6575);
        assert_eq!(model.flecks.side, 128);
    }

    #[test]
    fn star_fills_the_middle_and_leaves_the_corners_clear() {
        let model = model().expect("the star assets load");
        for golden in [true, false] {
            let look = Look {
                grad1: 0xFEC846,
                grad2: 0xEC920A,
                golden,
            };
            let image = render(model, 84, 81, Pose::default(), look, 1.);
            assert!(image.get_pixel(42, 40).0[3] > 200, "centre is drawn");
            assert_eq!(image.get_pixel(1, 1).0[3], 0, "corner is clear");
        }
    }
}
