//! The real size of a picture sent as a file. TDLib only knows the size of
//! its thumbnail (at most 320 px), so the viewer reads the file's own and
//! opens it as large as the same picture sent as a photo.

use super::*;
use crate::ui::image_decode::picture_size;
use std::path::Path;

/// The size of the shown picture file: not asked for yet, being read off the
/// UI thread (a step to another file drops the task), or read (`None` when
/// the file is not a picture).
#[derive(Default)]
pub(in crate::ui) enum FilePixels {
    #[default]
    Unread,
    Reading {
        file_id: FileId,
        task: Task<()>,
    },
    Read {
        file_id: FileId,
        size: Option<(u32, u32)>,
    },
}

impl FilePixels {
    fn file_id(&self) -> Option<FileId> {
        match self {
            Self::Unread => None,
            Self::Reading { file_id, .. } | Self::Read { file_id, .. } => Some(*file_id),
        }
    }
}

impl QiroApp {
    /// The media's size in the viewer, before it is fitted to the window.
    pub(super) fn viewer_natural_size(&self, item: &MediaViewerItem) -> Option<(i32, i32)> {
        if item.kind != MediaViewerKind::ImageFile {
            return item.natural_size;
        }
        match &self.viewer.extra.file_pixels {
            FilePixels::Read {
                file_id,
                size: Some((w, h)),
            } if *file_id == item.download_file_id => {
                Some((i32::try_from(*w).ok()?, i32::try_from(*h).ok()?))
            }
            _ => item.natural_size,
        }
    }

    /// Read the size of the picture file on screen, once per file. `shown`
    /// is the path being drawn: the thumbnail's until the file is here.
    pub(super) fn read_file_pixels(
        &mut self,
        item: &MediaViewerItem,
        files: &qiro::state::FileMap,
        shown: Option<&Path>,
        cx: &mut Context<Self>,
    ) {
        let file_id = item.download_file_id;
        let saves = self.session().map(|s| &s.media.folder_saves);
        if item.kind != MediaViewerKind::ImageFile
            || self.viewer.extra.file_pixels.file_id() == Some(file_id)
            || !file_is_ready(file_id, files, saves)
        {
            return;
        }
        let Some(path) = shown.map(Path::to_path_buf) else {
            return;
        };
        let task = self.run_off_ui_scoped_task(
            move || picture_size(&path).ok(),
            move |this, size, cx| {
                let read = FilePixels::Read { file_id, size };
                let before = std::mem::replace(&mut this.viewer.extra.file_pixels, read);
                // This is its own task's turn: let it finish.
                if let FilePixels::Reading { task, .. } = before {
                    task.detach();
                }
                cx.notify();
            },
            cx,
        );
        self.viewer.extra.file_pixels = FilePixels::Reading { file_id, task };
    }
}
