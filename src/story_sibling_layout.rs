//! Where the story viewer puts things in its window, ported from tdesktop's
//! layout (`Controller::initLayout`, `media_stories_controller.cpp:380-546`):
//! the story is as tall as the window allows, up to 540×960, with its header
//! over the picture and the reply row under it. The neighbour posters of a
//! viewer opened from the story tray are the story scaled down, as large as
//! the space beside it allows, a third of the way in from the window edge
//! and poking out of the window by at most a quarter of themselves.

/// `storiesMaxSize`.
const MAX_WIDTH: f32 = 540.;
const MAX_HEIGHT: f32 = 960.;
/// `storiesSideSkip`: kept free on each side of the story.
const SIDE_SKIP: f32 = 145.;
/// The story never shrinks under this for its sides, only for the window.
const WIDTH_MIN: f32 = 240.;
/// The least margin beside the story in a narrow window.
const EDGE_MIN: f32 = 16.;
const TOP_SKIP: f32 = 12.;
/// The reply row under the story with its margins.
const BOTTOM_FIELD: f32 = 72.;
/// The reply row's gap under the story and its height.
const CONTROLS_SKIP: f32 = 18.;
pub const CONTROLS_HEIGHT: f32 = 42.;
/// The reply row sticks out of the story by this much in all
/// (`storiesControlsExtend`), and stays wide enough to type in.
const CONTROLS_EXTEND: f32 = 8.;
const CONTROLS_WIDTH_MIN: f32 = 280.;

/// `kSiblingMultiplierDefault`, `kSiblingMultiplierMax`.
const MULTIPLIER_DEFAULT: f32 = 0.448;
const MULTIPLIER_MAX: f32 = 0.72;
/// `kSiblingOutsidePart`: how much of a sibling may leave the window.
const OUTSIDE_PART: f32 = 0.24;
/// `storiesSiblingWidthMin`: a sibling tries not to be narrower than this.
const SIBLING_WIDTH_MIN: f32 = 200.;
/// `storiesFieldMargin.bottom()`: the margin kept beside the story.
const FIELD_MARGIN: f32 = 12.;
/// `storiesControlSize`: the least gap between a sibling and the story.
const CONTROL_SIZE: f32 = 64.;
/// A sibling narrower than this is too small to read or hit, so a very
/// narrow window shows none.
const SIBLING_SHOWN_MIN: f32 = 48.;

/// The story and its reply row in window coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StoryLayout {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub controls_x: f32,
    pub controls_y: f32,
    pub controls_width: f32,
    /// `None` when there is no room for one at least 48 px wide.
    pub siblings: Option<SiblingLayout>,
}

/// Both siblings' size and their corners in window coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SiblingLayout {
    pub width: f32,
    pub height: f32,
    pub left_x: f32,
    pub right_x: f32,
    pub y: f32,
}

impl StoryLayout {
    pub fn for_window(window_width: f32, window_height: f32) -> Self {
        let available = (window_height - TOP_SKIP - BOTTOM_FIELD).max(1.);
        let width = (available.min(MAX_HEIGHT) * MAX_WIDTH / MAX_HEIGHT)
            .min((window_width - 2. * SIDE_SKIP).max(WIDTH_MIN))
            .min((window_width - 2. * EDGE_MIN).max(1.));
        let height = width * MAX_HEIGHT / MAX_WIDTH;
        let x = (window_width - width) / 2.;
        let y = TOP_SKIP + (available - height) / 2.;
        let controls_width = (width + CONTROLS_EXTEND)
            .max(CONTROLS_WIDTH_MIN)
            .min((window_width - EDGE_MIN).max(1.));
        Self {
            x,
            y,
            width,
            height,
            controls_x: (window_width - controls_width) / 2.,
            controls_y: y + height + CONTROLS_SKIP,
            controls_width,
            siblings: siblings(window_width, window_height, x, width),
        }
    }
}

impl Default for StoryLayout {
    fn default() -> Self {
        Self::for_window(1200., 800.)
    }
}

fn siblings(
    window_width: f32,
    window_height: f32,
    story_x: f32,
    story_width: f32,
) -> Option<SiblingLayout> {
    let width_for_siblings = window_width - story_width - 2. * FIELD_MARGIN;
    let width_max = width_for_siblings / (2. * (1. - OUTSIDE_PART));
    let width = story_width
        * MULTIPLIER_DEFAULT
            .max(SIBLING_WIDTH_MIN / story_width)
            .min(MULTIPLIER_MAX)
            .min(width_max / story_width);
    if !width.is_finite() || width < SIBLING_SHOWN_MIN {
        return None;
    }
    let height = width * MAX_HEIGHT / MAX_WIDTH;
    let left_available = story_x - width;
    let left_x = (left_available / 3.)
        .min(left_available - CONTROL_SIZE)
        .max(-(width * OUTSIDE_PART).round());
    Some(SiblingLayout {
        width,
        height,
        left_x,
        right_x: window_width - width - left_x,
        y: (window_height - height) / 2.,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn the_story_fills_the_height_over_the_reply_row() {
        let layout = StoryLayout::for_window(1200., 800.);
        assert!(close(layout.width, 402.75), "{layout:?}");
        assert!(close(layout.height, 716.), "{layout:?}");
        assert!(close(layout.x, 398.625), "{layout:?}");
        assert!(close(layout.y, 12.), "{layout:?}");
        assert!(close(layout.controls_width, 410.75), "{layout:?}");
        let siblings = layout.siblings.expect("room");
        assert!(close(siblings.width, 200.), "{layout:?}");
        assert!(close(siblings.left_x, 198.625 / 3.), "{layout:?}");
    }

    #[test]
    fn a_big_window_stops_at_the_largest_story() {
        let layout = StoryLayout::for_window(2560., 1440.);
        assert!(close(layout.width, MAX_WIDTH), "{layout:?}");
        assert!(close(layout.height, MAX_HEIGHT), "{layout:?}");
        assert!(close(layout.y, 12. + (1356. - 960.) / 2.), "{layout:?}");
    }

    #[test]
    fn a_window_with_no_room_beside_the_story_has_no_siblings() {
        assert_eq!(StoryLayout::for_window(300., 800.).siblings, None);
    }

    #[test]
    fn everything_stays_in_place_in_any_window() {
        for width in (380..3000).step_by(37) {
            for height in (400..1700).step_by(53) {
                let (w, h) = (width as f32, height as f32);
                let layout = StoryLayout::for_window(w, h);
                assert!(layout.x >= 0. && layout.y >= TOP_SKIP - 0.01, "{layout:?}");
                assert!(
                    layout.controls_y + CONTROLS_HEIGHT <= h + 0.01,
                    "{w}x{h}: {layout:?}"
                );
                assert!(layout.controls_x >= 0., "{layout:?}");
                let Some(siblings) = layout.siblings else {
                    continue;
                };
                assert!(siblings.width >= SIBLING_SHOWN_MIN);
                assert!(
                    siblings.left_x + siblings.width <= layout.x + 0.01
                        && siblings.right_x >= layout.x + layout.width - 0.01,
                    "{w}x{h}: {layout:?}"
                );
            }
        }
    }
}
