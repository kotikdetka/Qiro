//! What Paint draws with (tdesktop `color_picker.cpp`): the colour button
//! and its palette, the five brushes with their animations, and the brush
//! size at the left of the canvas.
#![deny(clippy::indexing_slicing)]

use super::bars::ink_on_layer;
use super::paint::{Brush, MIN_SIZE_RATIO, PALETTE};
use super::{Panel, StoryEditor, TextEdit};
use crate::ui::app::QiroApp;
use crate::ui::motion::{self, Glide};
use crate::ui::photo_editor::preview_of;
use gpui_kit::component::button::*;
use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::sticker_playback::decode_tgs_bytes;
use qiro::story_scene::{ItemKind, Rgba as SceneRgba};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// tdesktop `photoEditorColorButtonSize` and `photoEditorToolButton*`.
const COLOR_BUTTON: f32 = 24.0;
const SWATCH: f32 = 20.0;
const BRUSH_ICON: f32 = 20.0;
const BRUSH_CELL: f32 = 38.0;
const BRUSH_DISC: f32 = 36.0;
const DISC_SLIDE: Duration = Duration::from_millis(120);
const HOVER_PLAY: Duration = Duration::from_millis(350);
const HOVER_FRAMES: usize = 60;

/// tdesktop `photoEditorBrushSizeControl*`.
const SIZE_HEIGHT: f32 = 280.0;
const SIZE_WIDTH: f32 = 64.0;
const SIZE_GROW: Duration = Duration::from_millis(160);

pub(super) fn hsla(color: SceneRgba) -> Hsla {
    gpui_kit::Rgba {
        r: f32::from(color.r) / 255.0,
        g: f32::from(color.g) / 255.0,
        b: f32::from(color.b) / 255.0,
        a: f32::from(color.a) / 255.0,
    }
    .into()
}

fn scene_rgba(color: Hsla) -> SceneRgba {
    let color = gpui_kit::Rgba::from(color);
    let part = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    SceneRgba::rgb(part(color.r), part(color.g), part(color.b))
}

/// The rainbow ring around the current colour: a conical gradient from 15
/// degrees.
fn rainbow_ring() -> Arc<RenderImage> {
    static RING: OnceLock<Arc<RenderImage>> = OnceLock::new();
    const STOPS: [[f32; 3]; 8] = [
        [235.0, 75.0, 75.0],
        [255.0, 165.0, 0.0],
        [255.0, 255.0, 0.0],
        [143.0, 206.0, 0.0],
        [0.0, 255.0, 255.0],
        [96.0, 128.0, 228.0],
        [238.0, 130.0, 238.0],
        [235.0, 75.0, 75.0],
    ];
    RING.get_or_init(|| {
        const SCALE: f32 = 4.0;
        let side = (COLOR_BUTTON * SCALE) as u32;
        let (center, width) = (side as f32 / 2.0, 2.0 * SCALE);
        let image = image::RgbaImage::from_fn(side, side, |x, y| {
            let (dx, dy) = (x as f32 + 0.5 - center, center - y as f32 - 0.5);
            let radius = dx.hypot(dy);
            let inside = (center - radius).min(radius - (center - width));
            let alpha = (inside + 0.5).clamp(0.0, 1.0);
            let at = (dy.atan2(dx).to_degrees() - 15.0).rem_euclid(360.0) / 360.0 * 7.0;
            let from = STOPS.get(at as usize).copied().unwrap_or([0.0; 3]);
            let to = STOPS.get(at as usize + 1).copied().unwrap_or(from);
            let mix = at.fract();
            let [r, g, b] = [0, 1, 2].map(|part: usize| {
                let (from, to) = (from.get(part), to.get(part));
                let (from, to) = (from.copied().unwrap_or(0.0), to.copied().unwrap_or(0.0));
                (from + (to - from) * mix).round() as u8
            });
            image::Rgba([r, g, b, (alpha * 255.0) as u8])
        });
        preview_of(&image)
    })
    .clone()
}

impl StoryEditor {
    /// The colour that is being worked with: the typed text's, the selected
    /// text's or shape's, else the brush's.
    fn current_color(&self) -> SceneRgba {
        match &self.text {
            TextEdit::Typing { item, .. } => item.color,
            TextEdit::None => self
                .selected()
                .into_iter()
                .find_map(|number| match &self.scene.item(number)?.kind {
                    ItemKind::Text(text) => Some(text.color),
                    ItemKind::Shape(shape) => Some(shape.color),
                    _ => None,
                })
                .unwrap_or(self.brushes.color()),
        }
    }

    /// Something here takes a colour: blur and the eraser have none.
    fn takes_color(&self) -> bool {
        matches!(self.text, TextEdit::Typing { .. })
            || !self.selected().is_empty()
            || self.brushes.tool.colored()
    }
}

/// The colour editor behind the palette's "+".
struct ColorMore {
    picker: Entity<ColorPickerState>,
    _picked: Subscription,
}

impl QiroApp {
    /// The colour button: opens the palette in place of the brushes.
    pub(super) fn story_editor_color_button(
        &self,
        editor: &StoryEditor,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !editor.takes_color() {
            return None;
        }
        let ring = rainbow_ring();
        Some(
            div()
                .id("story-editor-color-button")
                .role(gpui_kit::Role::Button)
                .aria_label(tr(keys::Q_STORY_EDITOR_COLOR_PICK))
                .relative()
                .flex_none()
                .size(px(COLOR_BUTTON))
                .rounded_full()
                .cursor_pointer()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| {
                            let _ = window.paint_image(
                                bounds,
                                bounds,
                                Corners::default(),
                                ring,
                                0,
                                false,
                            );
                        },
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .child(
                    div()
                        .absolute()
                        .inset(px(4.))
                        .rounded_full()
                        .bg(hsla(editor.current_color())),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.edit_story(cx, |editor| editor.panel = Panel::Palette);
                }))
                .into_any_element(),
        )
    }

    /// The ten colours and "+", which opens a colour editor.
    pub(super) fn story_editor_palette(
        &self,
        editor: &StoryEditor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = editor.current_color();
        let app = self.scoped_app(cx);
        let more = window.use_keyed_state("story-editor-color-more", cx, |window, cx| {
            let picker =
                cx.new(|cx| ColorPickerState::new(window, cx).default_value(hsla(current)));
            // window-scope: `ScopedApp::update` puts the palette's window in place.
            let _picked = cx.subscribe(&picker, move |_, _, event: &ColorPickerEvent, cx| {
                if let ColorPickerEvent::Change(Some(color)) = event {
                    let color = scene_rgba(*color);
                    let _ = app.update(cx, |this, cx| {
                        this.edit_story(cx, |editor| {
                            editor.set_color(color);
                            editor.panel = Panel::None;
                        });
                    });
                }
            });
            ColorMore { picker, _picked }
        });
        let picker = more.read(cx).picker.clone();
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .children(PALETTE.iter().enumerate().map(|(index, color)| {
                let color = *color;
                let number = (index + 1).to_string();
                div()
                    .id(("story-editor-color", index as u64))
                    .role(gpui_kit::Role::Button)
                    .aria_label(tr_with(keys::Q_STORY_EDITOR_COLOR, &[("number", &number)]))
                    .flex_none()
                    .size(px(SWATCH))
                    .rounded_full()
                    .bg(hsla(color))
                    .border_2()
                    .border_color(if color == current {
                        gpui_kit::white()
                    } else {
                        gpui_kit::white().opacity(0.2)
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_story(cx, |editor| {
                            editor.set_color(color);
                            editor.panel = Panel::None;
                        });
                    }))
            }))
            .child(
                ColorPicker::new(&picker)
                    .icon(gpui_kit::assets::IconName::Plus)
                    .accessibility_label(tr(keys::Q_STORY_EDITOR_COLOR_PICK))
                    .small(),
            )
            .into_any_element()
    }

    /// The five brushes; a disc slides under the chosen one.
    pub(super) fn story_editor_brushes(
        &self,
        editor: &StoryEditor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = editor.brushes.tool;
        let now = Instant::now();
        let slot = current as u8 as f32;
        let disc = window.use_keyed_state("story-editor-tool-disc", cx, |_, _| {
            Glide::settled(slot, now, motion::ease_out_circ)
        });
        let (at, moving) = disc.update(cx, |disc, cx| {
            let animate = !cx.reduce_motion();
            disc.go(slot, DISC_SLIDE, animate, now);
            (disc.value(now), disc.animating(now))
        });
        if moving {
            window.request_animation_frame();
        }
        div()
            .relative()
            .flex()
            .items_center()
            .child(
                div()
                    .absolute()
                    .left(px(at * BRUSH_CELL + (BRUSH_CELL - BRUSH_DISC) / 2.0))
                    .top(px((BRUSH_CELL - BRUSH_DISC) / 2.0))
                    .size(px(BRUSH_DISC))
                    .rounded_full()
                    .bg(gpui_kit::white().opacity(0.35)),
            )
            .children(Brush::ALL.into_iter().map(|brush| {
                let (file, label) = brush_look(brush);
                div()
                    .id(("story-editor-tool", brush as u64))
                    .role(gpui_kit::Role::Button)
                    .aria_label(label)
                    .relative()
                    .flex_none()
                    .size(px(BRUSH_CELL))
                    .rounded_full()
                    .cursor_pointer()
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(label).build(window, cx)
                    })
                    .child(BrushArt { brush, file })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_story(cx, |editor| editor.brushes.tool = brush);
                    }))
            }))
            .into_any_element()
    }

    /// The brush size: a thin line at the left edge that opens into a
    /// wedge with a round handle under the pointer.
    pub(super) fn story_editor_size_slider(
        &self,
        editor: &StoryEditor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = Instant::now();
        let state = window.use_keyed_state("story-editor-size", cx, |_, _| SizeGrip {
            held: Grip::Rest,
            open: Glide::settled(0.0, now, motion::ease_out_circ),
            bounds: Rc::default(),
        });
        let (open, moving, bounds_cell) = {
            let grip = state.read(cx);
            (
                grip.open.value(now),
                grip.open.animating(now),
                grip.bounds.clone(),
            )
        };
        if moving {
            window.request_animation_frame();
        }
        let ratio = editor.brushes.size_ratio();
        let app = cx.entity().downgrade();
        let hover = state.clone();
        div()
            .id("story-editor-size")
            .role(gpui_kit::Role::Slider)
            .aria_label(tr(keys::Q_STORY_EDITOR_BRUSH_SIZE))
            .w(px(SIZE_WIDTH))
            .h(px(SIZE_HEIGHT))
            .occlude()
            .cursor_pointer()
            .on_hover(move |over, _, cx| {
                let to = if *over { 1.0 } else { 0.0 };
                hover.update(cx, |grip, cx| {
                    if grip.held == Grip::Rest {
                        let animate = !cx.reduce_motion();
                        grip.open.go(to, SIZE_GROW, animate, Instant::now());
                        cx.notify();
                    }
                });
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| {
                        bounds_cell.set(Some(bounds));
                        paint_wedge(window, bounds, ratio, open);
                        let set = {
                            let cell = bounds_cell.clone();
                            move |at: Point<Pixels>, cx: &mut App| {
                                let Some(ratio) = ratio_at(cell.get(), at) else {
                                    return;
                                };
                                let _ = app.update(cx, |this, cx| {
                                    this.edit_story(cx, |editor| {
                                        editor.brushes.set_size_ratio(ratio);
                                    });
                                });
                            }
                        };
                        let (down, press) = (state.clone(), set.clone());
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture
                                && event.button == MouseButton::Left
                                && bounds.contains(&event.position)
                            {
                                down.update(cx, |grip, _| grip.held = Grip::Held);
                                press(event.position, cx);
                            }
                        });
                        let drag = state.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture
                                && event.pressed_button == Some(MouseButton::Left)
                                && drag.read(cx).held == Grip::Held
                            {
                                set(event.position, cx);
                            }
                        });
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture
                                && event.button == MouseButton::Left
                                && state.read(cx).held == Grip::Held
                            {
                                let over = bounds.contains(&event.position);
                                state.update(cx, |grip, cx| {
                                    grip.held = Grip::Rest;
                                    let to = if over { 1.0 } else { 0.0 };
                                    let animate = !cx.reduce_motion();
                                    grip.open.go(to, SIZE_GROW, animate, Instant::now());
                                    cx.notify();
                                });
                            }
                        });
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grip {
    Rest,
    Held,
}

struct SizeGrip {
    held: Grip,
    /// 0 is the thin line, 1 the open wedge.
    open: Glide,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

/// The size under the pointer: the biggest brush at the top.
fn ratio_at(bounds: Option<Bounds<Pixels>>, at: Point<Pixels>) -> Option<f32> {
    let bounds = bounds?;
    let down = (at.y - bounds.top()) / bounds.size.height;
    Some((1.0 - down).clamp(MIN_SIZE_RATIO, 1.0))
}

fn paint_wedge(window: &mut Window, bounds: Bounds<Pixels>, ratio: f32, open: f32) {
    const STEPS: usize = 12;
    let lerp = |from: f32, to: f32| from + (to - from) * open;
    let (top, bottom) = (lerp(3.0, 12.5), lerp(3.0, 2.0));
    let center = bounds.left() + px(lerp(0.0, 14.0 + 12.5));
    let height = bounds.size.height / px(1.0);
    let half = |side: f32, turn: f32, y: f32| {
        point(
            center + px(side * turn.cos()),
            bounds.top() + px(y - side * turn.sin()),
        )
    };
    let arc = |step: usize| std::f32::consts::PI * step as f32 / STEPS as f32;
    let mut path = PathBuilder::fill();
    path.move_to(half(top, 0.0, top));
    for step in 1..=STEPS {
        path.line_to(half(top, arc(step), top));
    }
    for step in 0..=STEPS {
        path.line_to(half(
            bottom,
            std::f32::consts::PI + arc(step),
            height - bottom,
        ));
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, gpui_kit::white().opacity(lerp(96.0, 176.0) / 255.0));
    }
    if open > 0.0 {
        let radius = (3.0 + (top - 3.0) * ratio + 2.0) * open;
        let y = (height * (1.0 - ratio)).clamp(radius, height - radius);
        window.paint_quad(
            fill(
                Bounds::centered_at(
                    point(center, bounds.top() + px(y)),
                    size(px(radius * 2.0), px(radius * 2.0)),
                ),
                gpui_kit::white().opacity(244.0 / 255.0 * open),
            )
            .corner_radii(px(radius)),
        );
    }
}

fn brush_look(brush: Brush) -> (&'static [u8], &'static str) {
    match brush {
        Brush::Pen => (
            include_bytes!("../../../assets/animations/photo_editor_pen.tgs"),
            tr(keys::Q_STORY_EDITOR_PEN),
        ),
        Brush::Arrow => (
            include_bytes!("../../../assets/animations/photo_editor_arrow.tgs"),
            tr(keys::PHOTO_EDITOR_SHAPE_ARROW),
        ),
        Brush::Marker => (
            include_bytes!("../../../assets/animations/photo_editor_marker.tgs"),
            tr(keys::Q_STORY_EDITOR_MARKER),
        ),
        Brush::Blur => (
            include_bytes!("../../../assets/animations/photo_editor_blur.tgs"),
            tr(keys::Q_STORY_EDITOR_BLUR),
        ),
        Brush::Eraser => (
            include_bytes!("../../../assets/animations/photo_editor_eraser.tgs"),
            tr(keys::Q_STORY_EDITOR_ERASER),
        ),
    }
}

/// A brush's picture: still on its first frame, played once under the
/// pointer.
#[derive(IntoElement)]
struct BrushArt {
    brush: Brush,
    file: &'static [u8],
}

struct ArtState {
    frames: Option<Arc<RenderImage>>,
    played: Option<Instant>,
}

fn art_frames(file: &[u8], edge: usize) -> Option<Arc<RenderImage>> {
    let side = u32::try_from(edge).ok()?;
    let clip = decode_tgs_bytes(file, edge, HOVER_FRAMES, 60.).ok()?;
    let frames: smallvec::SmallVec<[image::Frame; 1]> = clip
        .frames
        .into_iter()
        .filter_map(|pixels| image::RgbaImage::from_raw(side, side, pixels).map(image::Frame::new))
        .collect();
    (!frames.is_empty()).then(|| Arc::new(RenderImage::new(frames)))
}

/// The frame due `age` into the play, the first once it is over.
fn art_frame(age: Option<Duration>, frames: usize) -> usize {
    age.filter(|age| *age < HOVER_PLAY)
        .map(|age| (age.as_secs_f32() / HOVER_PLAY.as_secs_f32() * frames as f32) as usize)
        .map_or(0, |frame| frame.min(frames.saturating_sub(1)))
}

impl RenderOnce for BrushArt {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let edge = (BRUSH_ICON * window.scale_factor()).round() as usize;
        let file = self.file;
        let state =
            window.use_keyed_state(("story-editor-tool-art", self.brush as u64), cx, |_, cx| {
                cx.on_release(|art: &mut ArtState, cx| {
                    if let Some(frames) = art.frames.take() {
                        cx.drop_image(frames, None);
                    }
                })
                .detach();
                ArtState {
                    frames: art_frames(file, edge),
                    played: None,
                }
            });
        let art = state.read(cx);
        let still = motion::held() || motion::interface_animations_off();
        let age = art.played.map(|since| since.elapsed()).filter(|_| !still);
        let shown = art.frames.clone().map(|frames| {
            let frame = art_frame(age, frames.frame_count());
            (frames, frame)
        });
        if age.is_some_and(|age| age < HOVER_PLAY) {
            window.request_animation_frame();
        }
        div()
            .id(("story-editor-tool-icon", self.brush as u64))
            .size_full()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .on_hover(move |over, _, cx| {
                if *over {
                    state.update(cx, |art, cx| {
                        art.played = Some(Instant::now());
                        cx.notify();
                    });
                }
            })
            .when_some(shown, |this, (frames, frame)| {
                this.child(crate::ui::lottie_once::frame_canvas(
                    frames,
                    frame,
                    px(BRUSH_ICON),
                ))
            })
    }
}

/// An icon button of the paint bar.
pub(super) fn history_button(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    off: bool,
    cx: &App,
) -> Button {
    let ink = gpui_kit::white().opacity(if off { 0.15 } else { 0.85 });
    Button::new(id)
        .icon(Icon::empty().path(icon).size(px(24.)).text_color(ink))
        .custom(ink_on_layer(ink, cx))
        .size(px(40.))
        .rounded_full()
        .disabled(off)
        .tooltip(label)
        .accessibility_label(label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    #[test]
    fn every_brush_animation_decodes() {
        for brush in Brush::ALL {
            let (file, _) = brush_look(brush);
            assert!(art_frames(file, 20).is_some_and(|frames| frames.frame_count() > 1));
        }
    }

    #[test]
    fn a_hovered_brush_plays_once_and_rests_on_its_first_frame() {
        assert_eq!(art_frame(None, 30), 0);
        assert_eq!(art_frame(Some(HOVER_PLAY / 2), 30), 15);
        assert_eq!(art_frame(Some(HOVER_PLAY), 30), 0);
    }

    #[test]
    fn the_size_slider_has_the_biggest_brush_on_top() {
        let bounds = Some(Bounds::new(
            point(px(0.), px(100.)),
            size(px(64.), px(200.)),
        ));
        assert_eq!(ratio_at(bounds, point(px(5.), px(100.))), Some(1.0));
        assert_eq!(ratio_at(bounds, point(px(5.), px(200.))), Some(0.5));
        assert_eq!(
            ratio_at(bounds, point(px(5.), px(900.))),
            Some(MIN_SIZE_RATIO)
        );
    }
}
