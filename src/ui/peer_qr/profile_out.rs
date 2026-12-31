//! What a profile screenshot can become (Telegram Desktop's profile
//! screenshot box): the menus on Copy and Share, and the copy or file each
//! row makes. A row waits for the background's premium emoji to load.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::Export;
use super::export::{COPIES_PICTURES, Picture, render_png};
use super::gif::render_gif;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::peer_qr::state::QrToast;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a picture waits for its emoji.
const EMOJI_WAIT: Duration = Duration::from_secs(6);

/// The menu open over the screenshot's buttons.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui) enum OutMenu {
    #[default]
    Closed,
    Copy,
    Share,
}

/// A row of the menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum ProfileOut {
    CopyPicture,
    CopyGif,
    Share,
    SavePicture,
    SaveGif,
}

impl OutMenu {
    fn rows(self) -> &'static [ProfileOut] {
        match self {
            Self::Closed => &[],
            Self::Copy => &[ProfileOut::CopyPicture, ProfileOut::CopyGif],
            Self::Share => &[
                ProfileOut::Share,
                ProfileOut::SavePicture,
                ProfileOut::SaveGif,
            ],
        }
    }
}

impl ProfileOut {
    fn face(self) -> (&'static str, IconName, &'static str) {
        match self {
            Self::CopyPicture => (
                "peer-qr-out-copy",
                IconName::Copy,
                tr(keys::Q_QR_BOX_COPY_PICTURE),
            ),
            Self::CopyGif => (
                "peer-qr-out-copy-gif",
                IconName::Film,
                tr(keys::Q_QR_BOX_COPY_GIF),
            ),
            Self::Share => (
                "peer-qr-out-share",
                IconName::Share2,
                tr(keys::GROUP_INVITE_CONTEXT_SHARE),
            ),
            Self::SavePicture => (
                "peer-qr-out-save",
                IconName::Download,
                tr(keys::SETTINGS_SAVE),
            ),
            Self::SaveGif => (
                "peer-qr-out-save-gif",
                IconName::Film,
                tr(keys::Q_QR_BOX_SAVE_GIF),
            ),
        }
    }
}

/// `qiro_profile_20261231_142530.png`.
fn file_name(now: i64, extension: &str) -> String {
    let at = qiro::local_time::civil_local(now);
    format!(
        "qiro_profile_{:04}{:02}{:02}_{:02}{:02}{:02}.{extension}",
        at.year,
        at.month,
        at.day,
        at.hour,
        at.minute,
        now.rem_euclid(60)
    )
}

/// `name` in `folder`, numbered when it is taken.
fn free_path(folder: &Path, name: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let first = folder.join(name);
    if !taken(&first) {
        return first;
    }
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    (2..1000)
        .map(|number| folder.join(format!("{stem}_{number}.{extension}")))
        .find(|path| !taken(path))
        .unwrap_or(first)
}

fn pictures_dir() -> Option<PathBuf> {
    directories::UserDirs::new()?
        .picture_dir()
        .map(Path::to_path_buf)
}

/// The GIF on the clipboard: a file where files paste with their motion,
/// the picture itself on a Mac.
fn gif_clipboard(gif: Vec<u8>) -> Option<ClipboardEntry> {
    if cfg!(target_os = "macos") {
        return Some(ClipboardEntry::Image(gpui_kit::Image::from_bytes(
            ImageFormat::Gif,
            gif,
        )));
    }
    // The file must outlive the box: it is read when it is pasted.
    let folder = qiro::scratch::temp_work_dir("qiro-profile-gif");
    std::fs::create_dir_all(&folder).ok()?;
    let path = free_path(
        &folder,
        &file_name(qiro::local_time::now_unix(), "gif"),
        Path::exists,
    );
    std::fs::write(&path, gif).ok()?;
    Some(ClipboardEntry::ExternalPaths(ExternalPaths(
        [path].into_iter().collect(),
    )))
}

impl QiroApp {
    /// A press on Copy or Share of a profile screenshot: its menu opens.
    /// `false` when the button does its one thing at once.
    pub(super) fn qr_open_out_menu(&mut self, menu: OutMenu, cx: &mut Context<Self>) -> bool {
        if !self.qr_is_profile() || (menu == OutMenu::Copy && !COPIES_PICTURES) {
            return false;
        }
        if let Some(open) = self.peer_qr.open.as_mut()
            && matches!(open.export, Export::Idle)
        {
            open.out_menu = menu;
            cx.notify();
        }
        true
    }

    fn qr_choose_out(&mut self, out: ProfileOut, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.peer_qr.open.as_mut() else {
            return;
        };
        open.out_menu = OutMenu::Closed;
        cx.notify();
        match self.qr_picks_ready() {
            Some(true) => self.qr_make_out(out, window, cx),
            None => self.show_qr_toast(QrToast::EmojiNotLoaded, cx),
            Some(false) => {
                let timeout = self.spawn_screen(cx, async move |this, cx| {
                    cx.background_executor().timer(EMOJI_WAIT).await;
                    let _ = this.update(cx, |this, cx| this.qr_out_gave_up(cx));
                });
                if let Some(open) = self.peer_qr.open.as_mut() {
                    open.export = Export::Waiting {
                        out,
                        _timeout: timeout,
                    };
                }
            }
        }
    }

    fn qr_out_gave_up(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.peer_qr.open.as_mut() {
            open.export = Export::Idle;
        }
        self.show_qr_toast(QrToast::EmojiNotLoaded, cx);
    }

    /// Each frame: a row that waited for the emoji goes on once they are in.
    pub(super) fn qr_follow_waiting_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Export::Waiting { out, .. }) = self.peer_qr.open.as_ref().map(|open| &open.export)
        else {
            return;
        };
        let out = *out;
        match self.qr_picks_ready() {
            Some(false) => {}
            None => self.qr_out_gave_up(cx),
            Some(true) => {
                if let Some(open) = self.peer_qr.open.as_mut() {
                    open.export = Export::Idle;
                }
                self.defer_screen_in(window, cx, move |this, window, cx| {
                    this.qr_make_out(out, window, cx)
                });
            }
        }
    }

    fn qr_make_out(&mut self, out: ProfileOut, window: &mut Window, cx: &mut Context<Self>) {
        match out {
            ProfileOut::CopyPicture => self.qr_copy(window, cx),
            ProfileOut::Share => self.qr_share(window, cx),
            ProfileOut::CopyGif => self.qr_copy_gif(window, cx),
            ProfileOut::SavePicture => {
                let Some((_, picture)) = self.qr_shareable(window, cx) else {
                    return;
                };
                let name = file_name(qiro::local_time::now_unix(), "png");
                self.qr_export(
                    picture,
                    window,
                    move |renderer, picture| {
                        let folder = pictures_dir()?;
                        std::fs::create_dir_all(&folder).ok()?;
                        let path = free_path(&folder, &name, Path::exists);
                        std::fs::write(&path, render_png(renderer, picture)?).ok()?;
                        Some(path)
                    },
                    |this, path, _, cx| this.qr_saved(path, cx),
                    cx,
                );
            }
            ProfileOut::SaveGif => self.qr_save_gif(window, cx),
        }
    }

    fn qr_saved(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        let toast = match path {
            Some(path) => QrToast::SavedTo(path.display().to_string()),
            None => QrToast::SaveFailed,
        };
        self.show_qr_toast(toast, cx);
    }

    fn qr_copy_gif(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, picture)) = self.qr_shareable(window, cx) else {
            return;
        };
        self.qr_export(
            picture,
            window,
            |renderer, picture| gif_clipboard(render_gif(renderer, picture)?),
            |this, entry, _, cx| {
                let toast = match entry {
                    Some(entry) => {
                        cx.write_to_clipboard(ClipboardItem {
                            entries: vec![entry],
                        });
                        QrToast::GifCopied
                    }
                    None => QrToast::GifCopyFailed,
                };
                this.show_qr_toast(toast, cx);
            },
            cx,
        );
    }

    /// Ask where, then draw the GIF as it was when asked and write it there.
    fn qr_save_gif(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, mut picture)) = self.qr_shareable(window, cx) else {
            return;
        };
        picture.font = super::export::picture_font(window);
        let folder = pictures_dir().unwrap_or_else(|| PathBuf::from("."));
        let name = file_name(qiro::local_time::now_unix(), "gif");
        let picker = cx.prompt_for_new_path(&folder, Some(&name));
        let renderer = cx.svg_renderer();
        let task = self.spawn_screen(cx, async move |this, cx| {
            let chosen = picker.await.ok().and_then(Result::ok).flatten();
            let written = match chosen {
                None => None,
                Some(path) => Some(
                    cx.background_executor()
                        .spawn(async move { write_gif(&renderer, &picture, path) })
                        .await,
                ),
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(open) = this.peer_qr.open.as_mut() {
                    open.export = Export::Idle;
                }
                if let Some(path) = written {
                    this.qr_saved(path, cx);
                }
                cx.notify();
            });
        });
        if let Some(open) = self.peer_qr.open.as_mut() {
            open.export = Export::Rendering(task);
        }
        cx.notify();
    }

    /// The open menu over its button, and a cover that closes it.
    pub(super) fn qr_out_menu(
        &mut self,
        [copy, share]: [Point<Pixels>; 2],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(menu) = self.peer_qr.open.as_ref().map(|open| open.out_menu) else {
            return Vec::new();
        };
        let at = match menu {
            OutMenu::Closed => return Vec::new(),
            OutMenu::Copy => copy,
            OutMenu::Share => share,
        };
        let rows = menu.rows().iter().map(|out| {
            let (id, icon, label) = out.face();
            Button::new(id)
                .ghost()
                .icon(icon)
                .w_full()
                .justify_start()
                .child(div().flex_1().text_left().child(label))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.qr_choose_out(*out, window, cx)),
                )
        });
        let popover = cx.theme().popover;
        let menu_box = div()
            .id("peer-qr-out-menu")
            .debug_selector(|| "peer-qr-out-menu".into())
            .min_w(px(220.))
            .p_2()
            .flex()
            .flex_col()
            .rounded(px(26.))
            .bg(popover)
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(rows);
        let cover = deferred(
            anchored()
                .position_mode(AnchoredPositionMode::Window)
                .position(point(px(0.), px(0.)))
                .child(
                    div()
                        .id("peer-qr-out-dismiss")
                        .w(window.viewport_size().width)
                        .h(window.viewport_size().height)
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(open) = this.peer_qr.open.as_mut() {
                                    open.out_menu = OutMenu::Closed;
                                }
                                cx.notify();
                            }),
                        ),
                ),
        )
        .with_priority(gpui_base::POPUP_PRIORITY - 1)
        .into_any_element();
        let popup = deferred(
            anchored()
                .position_mode(AnchoredPositionMode::Local)
                .position(at)
                .anchor(match menu {
                    OutMenu::Share => Anchor::BottomRight,
                    OutMenu::Copy | OutMenu::Closed => Anchor::BottomLeft,
                })
                .snap_to_window_with_margin(px(8.))
                .child(menu_box.with_animation(
                    "peer-qr-out-menu-in",
                    Animation::new(crate::ui::surface_reveal::ENTER),
                    |menu, shown| menu.opacity(shown),
                )),
        )
        .with_priority(gpui_base::POPUP_PRIORITY)
        .into_any_element();
        vec![cover, popup]
    }
}

fn write_gif(renderer: &SvgRenderer, picture: &Picture, path: PathBuf) -> Option<PathBuf> {
    std::fs::write(&path, render_gif(renderer, picture)?).ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::free_path;
    use std::path::Path;

    #[test]
    fn a_second_picture_of_the_same_second_does_not_replace_the_first() {
        let folder = Path::new("pictures");
        let first = free_path(folder, "a.png", |_| false);
        assert_eq!(first, folder.join("a.png"));
        let second = free_path(folder, "a.png", |path| path == first);
        assert_eq!(second, folder.join("a_2.png"));
    }
}
