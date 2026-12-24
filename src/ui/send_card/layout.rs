//! How the send box lays out the tray: the photos and videos as the
//! messages they will be sent as (an album mosaic, or a plate each) and the
//! files as rows under them. Pure, so it is tested without a window.
#![deny(clippy::indexing_slicing)]

use qiro::album::{ALBUM_MIN_WIDTH, AlbumRect, layout_media_group};
use qiro::composer::{AttachmentKind, ComposerAttachment};

/// The previews' width: Telegram Desktop `sendMediaPreviewSize`.
pub(super) const MOSAIC_WIDTH: i32 = 308;
/// The gap between the tiles of a mosaic.
pub(super) const MOSAIC_GAP: i32 = 2;
/// The tallest a lone picture stands (`confirmMaxHeight`).
pub(super) const LONE_HEIGHT: i32 = 245;
/// The narrowest a lone picture is drawn (`sendMediaPreviewSize` floor) and
/// the lowest its plate stands.
const LONE_MIN_WIDTH: i32 = 20;
const PLATE_MIN_HEIGHT: i32 = 36;
/// The gap between the blocks of the box.
pub(super) const MESSAGE_GAP: i32 = 8;
/// The least the previews keep in a short window.
pub(super) const PREVIEW_FLOOR: i32 = 120;
/// What the box keeps of its height outside the previews and the options:
/// the title, a caption of one line, the buttons and the insets.
const BOX_OUTER: i32 = 168;
/// One more line of caption.
const CAPTION_LINE: i32 = 20;
/// The most lines the caption grows to (the composer's `auto_grow`).
const CAPTION_LINES: usize = 8;
/// A row of the options card.
pub(super) const OPTION_ROW: i32 = 50;

fn count(rows: usize) -> i32 {
    i32::try_from(rows).unwrap_or(i32::MAX)
}

/// The height the previews may take in a box that may stand `box_max` tall
/// (the window less the margin the dialog keeps at both edges). They scroll
/// past it, so the options, the caption and the buttons stay in view.
pub(super) fn scroll_room(box_max: i32, options: usize, caption_lines: usize) -> i32 {
    let more_lines = count(caption_lines.clamp(1, CAPTION_LINES)) - 1;
    let options = match count(options) {
        0 => 0,
        rows => rows.saturating_mul(OPTION_ROW).saturating_add(MESSAGE_GAP),
    };
    box_max
        .saturating_sub(BOX_OUTER + more_lines * CAPTION_LINE)
        .saturating_sub(options)
        .max(PREVIEW_FLOOR)
}

/// The tray split the way it is sent (`split_for_send`), by tray index:
/// the photo and video messages, then every file.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct TrayLayout {
    /// One entry per message; two or more indices make an album.
    pub(super) media: Vec<Vec<usize>>,
    pub(super) files: Vec<usize>,
}

impl TrayLayout {
    pub(super) fn of(tray: &[ComposerAttachment], grouped: bool) -> Self {
        let mut layout = Self::default();
        let mut start = 0;
        for group in ComposerAttachment::split_for_send(tray, grouped) {
            let indices: Vec<usize> = (start..start + group.len()).collect();
            start += group.len();
            let media = group
                .first()
                .is_some_and(|first| first.kind != AttachmentKind::Document);
            if media {
                layout.media.push(indices);
            } else {
                layout.files.extend(indices);
            }
        }
        layout
    }
}

/// How large a picture sent alone is drawn
/// (`AbstractSingleMediaPreview::preparePreview`): its own size, down to the
/// plate's width and to 1.5 of its width or [`LONE_HEIGHT`]. A video `grows`
/// to those limits; an unknown size is 4:3.
pub(super) fn lone_picture(size: Option<(i32, i32)>, grows: bool) -> (i32, i32) {
    let grows = grows || size.is_none();
    let (width, height) = size.unwrap_or((4, 3));
    let (own_width, own_height) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let limit = f64::from(MOSAIC_WIDTH);
    let mut width = if grows { limit } else { own_width.min(limit) };
    width = width.max(f64::from(LONE_MIN_WIDTH));
    let height = own_height * width / own_width;
    let max_height = (1.5 * width).min(f64::from(LONE_HEIGHT));
    if height > max_height {
        width = width * max_height / height;
    }
    let width = width.round().max(f64::from(LONE_MIN_WIDTH));
    (width as i32, height.min(max_height).round().max(1.) as i32)
}

/// The plate a lone `picture` is centred on.
pub(super) fn lone_plate(picture: (i32, i32)) -> AlbumRect {
    AlbumRect {
        x: 0,
        y: 0,
        width: MOSAIC_WIDTH,
        height: picture.1.max(PLATE_MIN_HEIGHT),
    }
}

/// The tiles of an album whose pictures are `sizes` (width, height).
pub(super) fn album_tiles(sizes: &[(i32, i32)]) -> Vec<AlbumRect> {
    layout_media_group(sizes, MOSAIC_WIDTH, ALBUM_MIN_WIDTH, MOSAIC_GAP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use qiro::album::layout_bounds;
    use std::path::PathBuf;

    fn item(name: &str, kind: AttachmentKind) -> ComposerAttachment {
        ComposerAttachment {
            id: Default::default(),
            path: PathBuf::from(name),
            kind,
            file_name: name.to_string(),
            spoiler: false,
            extras: Default::default(),
        }
    }

    #[test]
    fn media_go_as_albums_and_files_as_rows() {
        let tray = vec![
            item("a.png", AttachmentKind::Photo),
            item("b.mp4", AttachmentKind::Video),
            item("c.pdf", AttachmentKind::Document),
            item("d.png", AttachmentKind::Photo),
        ];
        let grouped = TrayLayout::of(&tray, true);
        assert_eq!(grouped.media, vec![vec![0, 1], vec![3]]);
        assert_eq!(grouped.files, vec![2]);

        let apart = TrayLayout::of(&tray, false);
        assert_eq!(apart.media, vec![vec![0], vec![1], vec![3]]);
        assert_eq!(apart.files, vec![2]);
    }

    #[test]
    fn options_and_caption_lines_come_out_of_the_previews_room() {
        let bare = scroll_room(700, 0, 0);
        assert_eq!(bare, 700 - BOX_OUTER);
        assert_eq!(scroll_room(700, 0, 1), bare, "one line is the caption");
        assert_eq!(bare - scroll_room(700, 2, 1), 2 * OPTION_ROW + MESSAGE_GAP);
        assert_eq!(bare - scroll_room(700, 0, 3), 2 * CAPTION_LINE);
        assert_eq!(scroll_room(700, 0, 8), scroll_room(700, 0, 200));
        assert_eq!(scroll_room(0, 3, 1), PREVIEW_FLOOR);
    }

    #[test]
    fn a_lone_picture_keeps_its_shape_within_the_plate() {
        let photo = |size| lone_picture(Some(size), false);
        assert_eq!(photo((1600, 900)), (308, 173));
        // A small one is not stretched.
        assert_eq!(photo((100, 80)), (100, 80));
        // A tall one stops at 1.5 of its width, then at the height cap.
        assert_eq!(photo((60, 600)), (20, 90));
        assert_eq!(photo((1000, 1000)), (245, 245));
        // A sliver of a panorama still has a plate to stand on.
        let line = photo((5000, 50));
        assert_eq!(line, (308, 3));
        assert_eq!(lone_plate(line).height, PLATE_MIN_HEIGHT);
        // A video fills the room, and so does a picture still being read.
        assert_eq!(lone_picture(Some((160, 90)), true), (308, 173));
        assert_eq!(lone_picture(None, false), (308, 231));
    }

    #[test]
    fn an_album_takes_the_whole_width() {
        let tiles = album_tiles(&[(800, 600), (800, 600), (600, 800)]);
        assert_eq!(tiles.len(), 3);
        assert_eq!(layout_bounds(&tiles).0, MOSAIC_WIDTH);
    }
}
