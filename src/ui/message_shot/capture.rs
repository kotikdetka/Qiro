//! Draws messages in a window nobody sees and reads the pixels back, at
//! three pixels to a point whatever the display and the interface scale.
#![deny(clippy::indexing_slicing)]

use super::super::chat_window::ScopedApp;
use super::super::interface_zoom::{current_zoom, with_zoom};
use super::compose::{INNER_PAD, Shot, crop_sides};
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use image::RgbaImage;
use qiro::ids::{ChatId, MessageId};
use std::cell::Cell;
use std::rc::Rc;

/// The widest a row of the wide look gets, with its sides.
const WIDTH: f32 = 600.;
const SIDE: f32 = 16.;
const QUALITY: f32 = 3.;
/// A picture of more pixels is drawn coarser, down to one to a point.
const MAX_PIXELS: f32 = 40_000_000.;
/// shortcut: messages past this height are left out of the picture, raise
/// it when pictures are written to disk in pieces.
const MAX_HEIGHT: f32 = 60_000.;
const CAPTION_WIDTH: f32 = 60.;

/// What the hidden window draws now.
#[derive(Clone, Copy, PartialEq)]
enum Scene {
    /// The messages, from this height down.
    Messages(f32),
    Caption,
}

struct Stage {
    app: ScopedApp,
    chat_id: ChatId,
    ids: Vec<MessageId>,
    scene: Rc<Cell<Scene>>,
    height: Rc<Cell<f32>>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stage = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .text_color(cx.theme().foreground);
        let from = match self.scene.get() {
            Scene::Caption => {
                return stage.child(
                    div()
                        .w(px(CAPTION_WIDTH))
                        .h(px(INNER_PAD))
                        .flex()
                        .items_center()
                        .justify_end()
                        .text_size(px(11.))
                        .font_semibold()
                        .text_color(gpui_kit::white())
                        .child("Qiro"),
                );
            }
            Scene::Messages(from) => from,
        };
        let rows = self
            .app
            .update(cx, |app, cx| app.shot_rows(self.chat_id, &self.ids, cx))
            .ok()
            .flatten();
        let height = self.height.clone();
        stage.child(
            div()
                .absolute()
                .top(px(-from))
                .left_0()
                .w(px(WIDTH))
                .px(px(SIDE))
                .children(rows)
                .child(
                    canvas(
                        move |bounds, _, _| height.set(bounds.size.height / px(1.)),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                ),
        )
    }
}

/// The hidden window. It stays open between captures, so pictures that
/// arrive late and fades that have begun are in the next one.
pub(super) struct Studio {
    app: AsyncApp,
    window: AnyWindowHandle,
    scene: Rc<Cell<Scene>>,
    height: Rc<Cell<f32>>,
}

impl Studio {
    /// `beside` is the window the box is in: the hidden one opens on its
    /// display. Not from inside an update of the app, which this draws.
    pub(super) fn open(
        app: &ScopedApp,
        chat_id: ChatId,
        ids: &[MessageId],
        beside: AnyWindowHandle,
        cx: &mut App,
    ) -> Option<Self> {
        let (scale, display) = beside
            .update(cx, |_, window, cx| {
                (window.scale_factor() / current_zoom(), window.display(cx))
            })
            .ok()?;
        let display = display.or_else(|| cx.primary_display())?;
        let screen = display.bounds();
        // Windows cuts a window at the screen's size.
        let fits = QUALITY.min(screen.size.width / px(1.) * scale / WIDTH);
        let open = |quality: f32, cx: &mut App| {
            let scene = Rc::new(Cell::new(Scene::Messages(0.)));
            let height = Rc::new(Cell::new(0.));
            let stage = Stage {
                app: app.clone(),
                chat_id,
                ids: ids.to_vec(),
                scene: scene.clone(),
                height: height.clone(),
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: screen.origin,
                    size: size(px(WIDTH * quality / scale), screen.size.height),
                })),
                titlebar: None,
                focus: false,
                show: false,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                display_id: Some(display.id()),
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            };
            let window = with_zoom(quality / scale, || {
                cx.open_window(options, |window, cx| {
                    let stage = cx.new(|_| stage);
                    cx.new(|cx| Root::new(stage, window, cx).bg(transparent_black()))
                })
            })
            .ok()?;
            Some(Self {
                app: cx.to_async(),
                window: window.into(),
                scene,
                height,
            })
        };
        let studio = open(fits, cx)?;
        let area = WIDTH * studio.height.get().min(MAX_HEIGHT);
        let quality = (MAX_PIXELS / area.max(1.)).sqrt().max(1.).min(fits);
        if quality == fits {
            return Some(studio);
        }
        drop(studio);
        open(quality, cx)
    }

    /// The messages as they are drawn now. `None` where the window's
    /// frames cannot be read back.
    pub(super) fn shoot(&self, cx: &mut App) -> Option<Shot> {
        self.window
            .update(cx, |_, window, cx| {
                let dpr = window.scale_factor();
                let mut draw = |scene| {
                    self.scene.set(scene);
                    window.refresh();
                    window.draw(cx).clear(cx);
                    window.capture_frame().ok()
                };
                let first = draw(Scene::Messages(0.))?;
                let (width, step) = first.dimensions();
                let width = width.min((WIDTH * dpr) as u32);
                let total = (self.height.get().min(MAX_HEIGHT) * dpr).ceil() as u32;
                if step == 0 || total == 0 {
                    return None;
                }
                let mut messages = RgbaImage::new(width, total);
                image::imageops::replace(&mut messages, &first, 0, 0);
                let mut top = step;
                while top < total {
                    let tile = draw(Scene::Messages(top as f32 / dpr))?;
                    image::imageops::replace(&mut messages, &tile, 0, i64::from(top));
                    top += step;
                }
                let caption = draw(Scene::Caption)?;
                let size = [CAPTION_WIDTH, INNER_PAD].map(|v| (v * dpr) as u32);
                Some(Shot {
                    content: crop_sides(&messages, dpr),
                    caption: image::imageops::crop_imm(&caption, 0, 0, size[0], size[1]).to_image(),
                    dpr,
                })
            })
            .ok()
            .flatten()
    }
}

/// The window goes with its owner, whichever way that ends. The app may be
/// in the middle of an update then, so it is closed right after.
impl Drop for Studio {
    fn drop(&mut self) {
        let window = self.window;
        // screen-scope: closes this one hidden window, whoever is on screen.
        // window-scope: touches no window state of the app.
        self.app
            .spawn(async move |cx| {
                let _ = cx.update_window(window, |_, window, _| window.remove_window());
            })
            .detach();
    }
}
