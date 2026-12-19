//! The picture of a photo or video quick reply, as mokaGram draws it in
//! the shortcut chat: the media fills the bubble's width, a video gets a
//! play badge and its length.

use super::super::app::QiroApp;
use super::super::message_media::photo_display_path;
use gpui_kit::assets::IconName;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::FileId;
use qiro::local_path::sandboxed_display_path;
use qiro::quick_replies::QuickReplyMessage;
use qiro::telegram::envelope::{MessageContent, MiniThumbnail};

/// The widest a picture is drawn (the bubble is at most 280 with its padding).
const PICTURE_WIDTH: f32 = 272.;
/// The tallest a picture is drawn.
const PICTURE_MAX_HEIGHT: f32 = 320.;

/// What a message's picture is made of.
struct Picture<'a> {
    files: Vec<FileId>,
    mini: Option<&'a MiniThumbnail>,
    size: (i32, i32),
    /// The video's length in seconds; none for a photo.
    video: Option<i32>,
}

fn picture_of(content: &MessageContent) -> Option<Picture<'_>> {
    match content {
        MessageContent::Photo(photo) => Some(Picture {
            files: photo
                .thumb_size()
                .into_iter()
                .chain(photo.largest_size())
                .map(|size| size.file_id)
                .collect(),
            mini: photo.minithumbnail.as_ref(),
            size: photo
                .largest_size()
                .map_or((1, 1), |size| (size.width, size.height)),
            video: None,
        }),
        MessageContent::Video(video) => Some(Picture {
            files: video.still_thumb().into_iter().collect(),
            mini: video.minithumbnail.as_ref(),
            size: (video.width, video.height),
            video: Some(video.duration),
        }),
        _ => None,
    }
    .map(|mut picture| {
        picture.mini = picture.mini.filter(|mini| !mini.data.is_empty());
        picture
    })
}

/// The drawn height for a picture of `size`, kept between a strip and
/// [`PICTURE_MAX_HEIGHT`].
fn picture_height((width, height): (i32, i32)) -> f32 {
    if width <= 0 || height <= 0 {
        return PICTURE_WIDTH * 0.75;
    }
    (PICTURE_WIDTH * height as f32 / width as f32).clamp(120., PICTURE_MAX_HEIGHT)
}

/// "0:07", "1:02:03".
fn duration_label(seconds: i32) -> String {
    let seconds = seconds.max(0);
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

impl QiroApp {
    /// The picture of a photo or video quick reply; none for anything else.
    pub(super) fn quick_reply_picture(
        &self,
        message: &QuickReplyMessage,
        cx: &App,
    ) -> Option<AnyElement> {
        let picture = picture_of(&message.content)?;
        let session = self.session()?;
        let roots = self.media_display_roots();
        let path = match &message.content {
            MessageContent::Photo(photo) => photo_display_path(photo, &session.media.files, &roots),
            _ => None,
        }
        .or_else(|| {
            picture.files.iter().find_map(|id| {
                session
                    .media
                    .files
                    .get(&id.0)
                    .and_then(|file| file.usable_path())
                    .and_then(|path| sandboxed_display_path(path, &roots))
            })
        });
        let image = match (path, picture.mini) {
            (Some(path), _) => Some(img(path).size_full().object_fit(ObjectFit::Cover)),
            (None, Some(mini)) => Some(
                img(super::super::mini_image::mini_image(mini))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            ),
            (None, None) => None,
        };
        let badge = |child: AnyElement| {
            div()
                .px_1p5()
                .py_0p5()
                .rounded(px(8.))
                .bg(gpui_kit::black().opacity(0.5))
                .text_color(gpui_kit::white())
                .text_xs()
                .child(child)
        };
        Some(
            div()
                .relative()
                .w(px(PICTURE_WIDTH))
                .h(px(picture_height(picture.size)))
                .rounded(px(12.))
                .overflow_hidden()
                .bg(cx.theme().muted)
                .children(image)
                .when_some(picture.video, |this, seconds| {
                    this.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .size(px(44.))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(gpui_kit::black().opacity(0.5))
                                    .text_color(gpui_kit::white())
                                    .child(Icon::new(IconName::Play).size(px(20.))),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(6.))
                            .left(px(6.))
                            .child(badge(duration_label(seconds).into_any_element())),
                    )
                })
                .into_any_element(),
        )
    }

    /// Ask once for the pictures of the open shortcut's messages that are
    /// not on disk yet.
    pub(super) fn ask_quick_reply_pictures(&mut self) {
        let Some(id) = self
            .dialogs
            .quick_replies_dialog
            .as_ref()
            .and_then(|d| match d.view {
                super::View::Shortcut { id, .. } => id,
                _ => None,
            })
        else {
            return;
        };
        let fresh: Vec<FileId> = match (self.session(), self.dialogs.quick_replies_dialog.as_ref())
        {
            (Some(session), Some(dialog)) => session
                .settings
                .quick_replies
                .messages_of(id)
                .iter()
                .filter_map(|message| picture_of(&message.content))
                .flat_map(|picture| picture.files)
                .filter(|file| {
                    !dialog.files_asked.contains(file)
                        && session
                            .media
                            .files
                            .get(&file.0)
                            .and_then(|f| f.usable_path())
                            .is_none()
                })
                .collect(),
            _ => return,
        };
        if fresh.is_empty() {
            return;
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let sent = live.driver.download_thumbnails(&fresh);
        if let Some(dialog) = self.dialogs.quick_replies_dialog.as_mut() {
            dialog.files_asked.extend(sent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{duration_label, picture_height};

    #[test]
    fn video_lengths_and_picture_heights_read_well() {
        assert_eq!(duration_label(7), "0:07");
        assert_eq!(duration_label(3723), "1:02:03");
        assert_eq!(picture_height((1280, 720)), 153.);
        assert_eq!(picture_height((720, 1280)), 320.);
        assert_eq!(picture_height((0, 0)), 204.);
    }
}
