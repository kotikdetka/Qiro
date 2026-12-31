//! «Скриншот сообщений»: chosen messages as a picture on a background,
//! with names and photos hidden by hand, to copy or to save.
#![deny(clippy::indexing_slicing)]

mod capture;
mod compose;
mod dialog;
mod own_background;

use super::QiroApp;
use super::chat_window::ScopedApp;
use super::status_note::StatusNote;
use capture::Studio;
use compose::{MaskTool, Part, Shot, compose};
use gpui_kit::*;
use image::RgbaImage;
use own_background::OwnBackground;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr, tr_with};
use qiro::message_shot::ShotLook;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// When the messages are drawn again after the box opened: photos and
/// emoji that were still loading are in the later pictures.
const RETAKES: [Duration; 3] = [
    Duration::from_millis(250),
    Duration::from_millis(950),
    Duration::from_millis(1800),
];
/// The picture in the box, in pixels: twice its width there.
const PREVIEW_WIDTH: u32 = 1104;
const PREVIEW_MAX_HEIGHT: u32 = 8000;

/// The open box.
pub(super) struct MessageShot {
    shot: Option<Arc<Shot>>,
    picture: Picture,
    masks: Vec<(Part, MaskTool)>,
    tool: MaskTool,
    /// The corners of the rectangle being drawn, in shares of the picture.
    drag: Option<[f32; 4]>,
    /// Where the picture was painted.
    painted: Rc<Cell<Bounds<Pixels>>>,
    own: Option<OwnBackground>,
    /// Draws the messages; ends with the box.
    _takes: Task<()>,
}

/// The picture of the box.
enum Picture {
    /// The messages have not been drawn yet.
    Drawing,
    /// The answer of `_task`; until then the box shows the one before.
    Composing {
        before: Option<Print>,
        _task: Task<()>,
    },
    Shown(Print),
    /// This computer's renderer gives no pixels back.
    Failed,
}

impl Picture {
    fn print(&self) -> Option<&Print> {
        match self {
            Self::Composing { before, .. } => before.as_ref(),
            Self::Shown(print) => Some(print),
            Self::Drawing | Self::Failed => None,
        }
    }

    fn into_print(self) -> Option<Print> {
        match self {
            Self::Composing { before, .. } => before,
            Self::Shown(print) => Some(print),
            Self::Drawing | Self::Failed => None,
        }
    }
}

/// A finished picture and what the box draws of it.
struct Print {
    image: Arc<RgbaImage>,
    content: Part,
    view: Arc<RenderImage>,
}

impl Print {
    fn of(shot: &Shot, look: &ShotLook, masks: &[(Part, MaskTool)]) -> Self {
        let picture = compose(shot, look, masks);
        let (width, height) = picture.image.dimensions();
        let scale = (PREVIEW_WIDTH as f32 / width as f32)
            .min(PREVIEW_MAX_HEIGHT as f32 / height as f32)
            .min(1.);
        let side = |v: u32| ((v as f32 * scale) as u32).max(1);
        let mut small = image::imageops::resize(
            &picture.image,
            side(width),
            side(height),
            image::imageops::FilterType::Triangle,
        );
        for pixel in small.pixels_mut() {
            // BGRA for GPUI.
            pixel.0.swap(0, 2);
        }
        Self {
            image: Arc::new(picture.image),
            content: picture.content,
            view: Arc::new(RenderImage::new(smallvec::SmallVec::from_buf([
                image::Frame::new(small),
            ]))),
        }
    }
}

impl Drop for Print {
    fn drop(&mut self) {
        super::image_budget::retire_all([self.view.clone()]);
    }
}

fn png(image: &RgbaImage) -> Option<Vec<u8>> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
    Some(bytes.into_inner())
}

fn save(image: &RgbaImage) -> Option<PathBuf> {
    let dirs = directories::UserDirs::new()?;
    let folder = dirs.picture_dir()?;
    std::fs::create_dir_all(folder).ok()?;
    let now = qiro::local_time::now_unix();
    let at = qiro::local_time::civil_local(now);
    let path = folder.join(format!(
        "qiro_{:04}{:02}{:02}_{:02}{:02}{:02}.png",
        at.year,
        at.month,
        at.day,
        at.hour,
        at.minute,
        now.rem_euclid(60)
    ));
    std::fs::write(&path, png(image)?).ok()?;
    Some(path)
}

impl QiroApp {
    /// Whether messages of this chat may leave it as a picture.
    pub(super) fn can_shoot(&self, chat_id: ChatId) -> bool {
        self.session().is_some_and(|session| {
            !session.is_secret_chat(chat_id) && !session.chat_has_protected_content(chat_id)
        })
    }

    pub(super) fn open_message_shot(
        &mut self,
        chat_id: ChatId,
        ids: Vec<MessageId>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.refused_while_locked() {
            return;
        }
        let beside = window.window_handle();
        let takes = self.spawn_scoped(cx, async move |app, cx| {
            let studio = cx.update(|cx| Studio::open(&app, chat_id, &ids, beside, cx));
            let Some(studio) = studio else {
                let _ = app.update(cx, |this, cx| this.message_shot_failed(cx));
                return;
            };
            let [first, second, third] = RETAKES;
            cx.background_executor().timer(first).await;
            retake(&app, &studio, cx);
            cx.background_executor().timer(second).await;
            retake(&app, &studio, cx);
            cx.background_executor().timer(third).await;
            retake(&app, &studio, cx);
        });
        self.message_ui.message_shot = Some(MessageShot {
            shot: None,
            picture: Picture::Drawing,
            masks: Vec::new(),
            tool: MaskTool::Blur,
            drag: None,
            painted: Default::default(),
            own: None,
            _takes: takes,
        });
        cx.notify();
    }

    /// The lock takes the box of every window.
    pub(in crate::ui) fn close_every_message_shot(&mut self, cx: &mut Context<Self>) {
        self.in_every_window(cx, |app, cx| app.close_message_shot(cx));
    }

    fn close_message_shot(&mut self, cx: &mut Context<Self>) {
        self.message_ui.message_shot = None;
        cx.notify();
    }

    fn message_shot_failed(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.message_ui.message_shot.as_mut()
            && open.shot.is_none()
        {
            open.picture = Picture::Failed;
            cx.notify();
        }
    }

    /// Put the picture together again: the messages, the look or what is
    /// hidden changed. A picture still being made is given up.
    fn compose_message_shot(&mut self, cx: &mut Context<Self>) {
        let look = self.chat_prefs.message_shot;
        let Some(open) = self.message_ui.message_shot.as_ref() else {
            return;
        };
        let Some(shot) = open.shot.clone() else {
            return;
        };
        let masks = open.masks.clone();
        let task = self.run_off_ui_scoped_task(
            move || Print::of(&shot, &look, &masks),
            |this, print, cx| {
                if let Some(open) = this.message_ui.message_shot.as_mut() {
                    open.picture = Picture::Shown(print);
                    cx.notify();
                }
            },
            cx,
        );
        if let Some(open) = self.message_ui.message_shot.as_mut() {
            let before = std::mem::replace(&mut open.picture, Picture::Drawing).into_print();
            open.picture = Picture::Composing {
                before,
                _task: task,
            };
        }
        cx.notify();
    }

    fn set_message_shot_look(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut ShotLook)) {
        self.set_chat_prefs(cx, |prefs| f(&mut prefs.message_shot));
        self.compose_message_shot(cx);
    }

    fn drag_message_shot(&mut self, step: DragStep, cx: &mut Context<Self>) {
        let Some(open) = self.message_ui.message_shot.as_mut() else {
            return;
        };
        let bounds = open.painted.get();
        let size = [bounds.size.width / px(1.), bounds.size.height / px(1.)];
        let share = |at: Point<Pixels>| {
            let at = at - bounds.origin;
            [
                (at.x / px(1.) / size[0].max(1.)).clamp(0., 1.),
                (at.y / px(1.) / size[1].max(1.)).clamp(0., 1.),
            ]
        };
        match step {
            DragStep::Down(at) => {
                let [x, y] = share(at);
                open.drag = open.picture.print().map(|_| [x, y, x, y]);
            }
            DragStep::Move(at) => {
                let Some([_, _, right, bottom]) = open.drag.as_mut() else {
                    return;
                };
                [*right, *bottom] = share(at);
            }
            DragStep::Up => {
                let Some(drag) = open.drag.take() else {
                    return;
                };
                let part = part_of(drag);
                let [_, _, w, h] = part.0;
                if w * size[0] > 6.
                    && h * size[1] > 6.
                    && let Some(print) = open.picture.print()
                {
                    let part = part.within(print.content);
                    open.masks.push((part, open.tool));
                    self.compose_message_shot(cx);
                }
            }
        }
        cx.notify();
    }

    fn undo_message_shot_mask(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.message_ui.message_shot.as_mut()
            && open.masks.pop().is_some()
        {
            self.compose_message_shot(cx);
        }
    }

    /// What makes the picture to copy or save, off the UI thread. While
    /// another is being made the one on screen may still show what was just
    /// hidden, so it is composed anew.
    fn finish_message_shot(&self) -> Option<impl FnOnce() -> Arc<RgbaImage> + Send + 'static> {
        let open = self.message_ui.message_shot.as_ref()?;
        let shown = match &open.picture {
            Picture::Shown(print) => Some(print.image.clone()),
            Picture::Drawing | Picture::Composing { .. } | Picture::Failed => None,
        };
        let (shot, masks) = (open.shot.clone()?, open.masks.clone());
        let look = self.chat_prefs.message_shot;
        Some(move || shown.unwrap_or_else(|| Arc::new(compose(&shot, &look, &masks).image)))
    }

    fn copy_message_shot(&mut self, cx: &mut Context<Self>) {
        let Some(image) = self.finish_message_shot() else {
            return;
        };
        self.run_off_ui_scoped_then(
            move || png(&image()),
            |this, bytes, cx| {
                let Some(bytes) = bytes else {
                    this.set_note(StatusNote::error(tr(keys::Q_EXTRAS_SHOT_FAILED)));
                    return cx.notify();
                };
                let image = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes);
                cx.write_to_clipboard(ClipboardItem::new_image(&image));
                this.set_note(StatusNote::info(tr(keys::Q_EXTRAS_SHOT_COPIED)));
                cx.notify();
            },
            cx,
        );
    }

    fn save_message_shot(&mut self, cx: &mut Context<Self>) {
        let Some(image) = self.finish_message_shot() else {
            return;
        };
        self.run_off_ui_scoped_then(
            move || save(&image()),
            |this, path, cx| {
                this.set_note(match path {
                    Some(path) => StatusNote::info(tr_with(
                        keys::Q_EXTRAS_SHOT_SAVED,
                        &[("path", &path.display().to_string())],
                    )),
                    None => StatusNote::error(tr(keys::Q_EXTRAS_SHOT_NOT_SAVED)),
                });
                cx.notify();
            },
            cx,
        );
    }
}

enum DragStep {
    Down(Point<Pixels>),
    Move(Point<Pixels>),
    Up,
}

/// The rectangle between two corners, whichever way it was drawn.
fn part_of([x, y, to_x, to_y]: [f32; 4]) -> Part {
    Part([x.min(to_x), y.min(to_y), (x - to_x).abs(), (y - to_y).abs()])
}

fn retake(app: &ScopedApp, studio: &Studio, cx: &mut AsyncApp) {
    let shot = cx.update(|cx| studio.shoot(cx));
    let _ = app.update(cx, |this, cx| {
        let Some(shot) = shot else {
            return this.message_shot_failed(cx);
        };
        if let Some(open) = this.message_ui.message_shot.as_mut()
            && open.shot.as_deref() != Some(&shot)
        {
            open.shot = Some(Arc::new(shot));
            this.compose_message_shot(cx);
        }
    });
}
