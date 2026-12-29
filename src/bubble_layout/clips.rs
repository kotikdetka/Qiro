//! Video, GIF and round video sizing (`history_view_gif.cpp`).

use super::*;

/// Which moving picture `Gif` lays out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipKind {
    /// An animation (`maxGifSize`).
    Gif,
    /// A video file (`maxMediaSize`).
    Video,
    /// A round video message (`maxVideoMessageSize`).
    VideoMessage,
}

impl ClipKind {
    const fn max_size(self) -> i32 {
        match self {
            Self::Gif => MAX_GIF_SIZE,
            Self::Video => MAX_MEDIA_SIZE,
            Self::VideoMessage => MAX_VIDEO_MESSAGE_SIZE,
        }
    }
}

/// `Gif::countThumbSize`: the clip fitted into `min(width_max, kind max)`
/// by its kind's box; returns the size and the capped width.
pub fn clip_thumb_size(dims: Size, kind: ClipKind, width_max: i32) -> (Size, i32) {
    let max_size = kind.max_size();
    let width_max = width_max.min(max_size);
    let dims = if dims.is_empty() {
        Size::new(max_size, max_size)
    } else {
        dims
    };
    (downscaled(dims, Size::new(width_max, max_size)), width_max)
}

/// `Gif::adjustHeightForLessCrop`: a clip widened by its bubble grows
/// toward its full height, by a third at most there. Here a phone's 9:16
/// clip gets all of it, so nothing is cut off and nothing is left beside it.
fn adjust_clip_height(clip: Size, current: Size) -> i32 {
    if clip.is_empty() {
        return current.h;
    }
    let full = i64::from(current.w) * i64::from(clip.h) / i64::from(clip.w);
    let phone = i64::from(current.w) * 16 / 9;
    let limit = (i64::from(current.h) * 4 / 3).max(phone);
    current.h.max(full.min(limit) as i32)
}

/// Whether a clip of `dims` fills `frame` (`DecideVideoFrameResize`): one
/// taller than the frame while half of it still shows, any other with a
/// twentieth cut off at most. Otherwise, or while its size is unknown, it
/// shows whole over a blurred copy of itself.
pub fn clip_fills(frame: Size, dims: Size) -> bool {
    if frame.is_empty() || dims.is_empty() {
        return false;
    }
    let across = i64::from(frame.w) * i64::from(dims.h);
    let down = i64::from(frame.h) * i64::from(dims.w);
    let taller = across > down && down * 2 >= across;
    taller || across.min(down) * 20 >= across.max(down) * 19
}

/// `Gif::countOptimalSize`. `status_width` is the duration/size label
/// drawn over a clip that is not playing (`GifMaxStatusWidth`).
pub fn clip_optimal(dims: Size, kind: ClipKind, context: MediaContext, status_width: i32) -> Size {
    let min_width = context.min_width(PHOTO_BUBBLE_MIN_WIDTH, MAX_MEDIA_SIZE);
    let (scaled, thumb_max_width) = clip_thumb_size(dims, kind, MSG_MAX_WIDTH);
    let mut max_width = scaled.w.max(min_width).min(thumb_max_width);
    let mut min_height = scaled.h.max(MIN_PHOTO_SIZE);
    if status_width > 0 {
        max_width = max_width.max(status_width + 2 * (DATE_IMG_DELTA + DATE_IMG_PADDING_X));
    }
    if context.has_bubble {
        max_width = max_width.max(context.caption_max_width());
        min_height = adjust_clip_height(scaled, Size::new(max_width, min_height));
    }
    Size::new(max_width, min_height)
}

/// `Gif::countCurrentSize` for `new_width`.
pub fn clip_current(
    dims: Size,
    kind: ClipKind,
    context: MediaContext,
    status_width: i32,
    new_width: i32,
) -> Size {
    let (scaled, thumb_max_width) = clip_thumb_size(dims, kind, new_width);
    let min_width_by_info = if context.info_width > 0 {
        context.info_width + 2 * (DATE_IMG_DELTA + DATE_IMG_PADDING_X)
    } else {
        0
    };
    let min_photo_width = MIN_PHOTO_SIZE.min(thumb_max_width);
    let mut width = scaled
        .w
        .max(min_width_by_info)
        .clamp(min_photo_width, thumb_max_width.max(min_photo_width));
    let mut height = scaled.h.max(MIN_PHOTO_SIZE);
    if status_width > 0 {
        width = width.max(status_width + 2 * (DATE_IMG_DELTA + DATE_IMG_PADDING_X));
    }
    if context.has_bubble {
        width = width.max(min_width_for_media(
            context.info_width,
            context.keyboard_width,
        ));
        let max_with_caption = MSG_MAX_WIDTH.min(context.caption_max_width());
        width = width.max(max_with_caption).min(thumb_max_width);
        height = adjust_clip_height(scaled, Size::new(width, height));
    }
    Size::new(width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_CAPTION: MediaContext = MediaContext {
        has_bubble: false,
        info_width: 0,
        keyboard_width: 0,
        caption_width: 0,
    };

    #[test]
    fn clips_follow_their_kind_box() {
        let dims = Size::new(1920, 1080);
        let (gif, _) = clip_thumb_size(dims, ClipKind::Gif, 430);
        assert_eq!(gif, Size::new(320, 180));
        let (video, _) = clip_thumb_size(dims, ClipKind::Video, 430);
        assert_eq!(video, Size::new(430, 241));
        let (round, _) = clip_thumb_size(Size::new(640, 640), ClipKind::VideoMessage, 430);
        assert_eq!(round, Size::new(240, 240));
        let bare = clip_current(dims, ClipKind::Video, NO_CAPTION, 60, 430);
        assert_eq!(bare, Size::new(430, 241));
        let gif_in_bubble = clip_current(
            dims,
            ClipKind::Gif,
            MediaContext {
                has_bubble: true,
                ..NO_CAPTION
            },
            60,
            430,
        );
        assert_eq!(gif_in_bubble, Size::new(320, 180));
        // The status label can widen a narrow clip.
        let narrow = clip_current(Size::new(100, 400), ClipKind::Gif, NO_CAPTION, 120, 430);
        assert_eq!(narrow.w, 144);
    }

    #[test]
    fn a_captioned_clip_leaves_nothing_beside_it() {
        let long = MediaContext {
            has_bubble: true,
            caption_width: 1000,
            ..NO_CAPTION
        };
        let frame = |w, h| clip_current(Size::new(w, h), ClipKind::Video, long, 0, 430);
        // A phone clip gets its full height.
        assert_eq!(frame(720, 1280).w, 430);
        assert!((760..=764).contains(&frame(720, 1280).h));
        assert!(clip_fills(frame(720, 1280), Size::new(720, 1280)));
        // A still taller one is cut at that height, down to half of it.
        assert_eq!(frame(720, 1600), Size::new(430, 764));
        assert!(clip_fills(frame(720, 1600), Size::new(720, 1600)));
        assert!(!clip_fills(frame(100, 1000), Size::new(100, 1000)));
        // 4:5 reaches its full height, landscape already had it.
        assert_eq!(frame(864, 1080), Size::new(430, 537));
        assert!(clip_fills(frame(864, 1080), Size::new(864, 1080)));
        assert!(clip_fills(frame(1280, 720), Size::new(1280, 720)));
        // A strip kept 100 high shows whole too.
        assert!(!clip_fills(frame(1000, 100), Size::new(1000, 100)));
        assert!(!clip_fills(frame(0, 0), Size::new(0, 0)));
    }
}
