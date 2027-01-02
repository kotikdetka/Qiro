//! The video avatar (tdesktop `PrepareProfileVideo`): a picked clip
//! opens the full video editor on it with a square crop and 1 to
//! 9.6 s; its "Done" encodes the 800 x 800 clip and sets it (or, for a
//! group, keeps it for the Edit box's Save) with the cover as the main
//! frame (`inputChatPhotoAnimation`). The editor is
//! `ui::video_editor`, the limits and the ffmpeg line
//! `qiro::profile_photo_video`.

use super::{ChosenPhoto, PhotoPreview, PhotoTarget, QiroApp, run_ffmpeg, work_dir};
use crate::ui::shell::DialogKind;
use gpui_kit::*;
use qiro::profile_photo_sources::ChatPhotoInput;
use qiro::profile_photo_video::{encode_args, main_frame_secs};

impl QiroApp {
    /// "Done" on an avatar: encode the clip, then ask for it as the
    /// profile photo. The editor stays, busy, until the encode ends; a
    /// failure is its note. Returns whether the dialog closes now (never:
    /// it closes itself when the request is sent).
    pub(in crate::ui) fn finish_avatar_video_editor(
        &mut self,
        target: PhotoTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(editor) = self.composer_ui.send_box.video_editor.as_mut() else {
            return true;
        };
        let Some(info) = editor.info().filter(|_| !editor.busy()) else {
            return false;
        };
        let edits = editor.edits();
        let input = editor.source.to_string_lossy().into_owned();
        if !editor.can_encode() {
            return false;
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        // Removed unless the profile photo request takes it, also when the
        // window or screen is gone before the encode ends.
        let output = qiro::scratch::OwnedFile::new(work_dir().join(format!("avatar-{stamp}.mp4")));
        let args = encode_args(&input, &output.path().to_string_lossy(), &edits, &info);
        let log = work_dir().join("encode.log");
        let worker = cx.background_spawn(async move { run_ffmpeg(&args, &log) });
        let job = self.spawn_scoped_in(window, cx, async move |this, cx| {
            let result = worker.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let current = this
                    .composer_ui
                    .send_box
                    .video_editor
                    .as_ref()
                    .is_some_and(|editor| editor.is_encoding());
                if !current {
                    return;
                }
                let still = this
                    .composer_ui
                    .send_box
                    .video_editor
                    .as_ref()
                    .and_then(|editor| editor.still_image());
                let sent = result.and_then(|()| {
                    let photo = ChosenPhoto {
                        input: ChatPhotoInput::Animation {
                            path: output.path().to_string_lossy().into_owned(),
                            main_frame_timestamp: main_frame_secs(&edits),
                        },
                        preview: still.map(PhotoPreview::Image),
                    };
                    this.take_chosen_photo(target, photo)
                });
                match sent {
                    Ok(()) => {
                        output.keep();
                        this.close_video_editor(cx);
                        this.close_kit_dialog_if_done(DialogKind::VideoEditor, window, cx);
                    }
                    Err(note) => {
                        drop(output);
                        this.video_encode_failed(note, cx);
                    }
                }
                cx.notify();
            });
        });
        if let Some(editor) = self.composer_ui.send_box.video_editor.as_mut() {
            editor.start_encode(info, job);
        }
        cx.notify();
        false
    }
}
