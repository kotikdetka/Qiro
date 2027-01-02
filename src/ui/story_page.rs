//! Phase 9.7 story-page UI state: the `StoryPage` overlay struct. Split out
//! of `ui/mod.rs` per the file-size directive — `ui/mod.rs` keeps the
//! `QiroApp` field, the `QiroApp` methods, and the render wiring.
#![deny(clippy::indexing_slicing)]

use super::QiroApp;
use gpui_kit::gpui::{Context, ScrollHandle, Window};
use qiro::ids::ChatId;
use qiro::story_album_picker::AlbumPicker;

/// A page over the profile: the story archive of one chat, or the stories
/// to pick for one of its albums. The posted stories and the albums
/// themselves are on the profile (`profile_stories.rs`). All mutations
/// round-trip through TDLib; the honest Checking/Sending/Succeeded/Failed
/// states live in `Session::story_page_ops` and render as the page's status
/// line.
pub(crate) struct StoryPage {
    pub(crate) chat_id: ChatId,
    /// The mutation the page waits on and what its answer does.
    pub(crate) wait: PageWait,
    /// The story picker of an album; the archive shows without it.
    pub(crate) picker: Option<AlbumPicker>,
    /// Scroll of the picker's grid: the next page loads near its end.
    pub(crate) picker_scroll: ScrollHandle,
    /// Scroll of the archive: the next page loads near its end
    /// (`story_albums/paging.rs`).
    pub(crate) archive_scroll: ScrollHandle,
    pub(crate) archive_asked: crate::ui::scroll_load::Asked,
    /// The picker's candidate count its thumbnails were last asked at: a
    /// page that arrives later asks for its own.
    pub(crate) thumbs_asked: crate::ui::scroll_load::Asked,
}

/// The one mutation of the page still on its way. It ends with its answer:
/// `Succeeded` runs the follow-up, a failure or a lost call leaves the page
/// as it was, with the failure on the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PageWait {
    Idle,
    /// The picker's adds and removes on album `album_id`.
    SavingPicker {
        album_id: i32,
        requests: Vec<qiro::ids::RequestId>,
    },
    /// The picker's adds on album `album_id` went out and its removes
    /// failed to send: the picker stays, and once the adds are answered
    /// `added` count as done, so a retry does not send them again.
    SavingPickerPartly {
        album_id: i32,
        requests: Vec<qiro::ids::RequestId>,
        added: Vec<i32>,
    },
}

impl StoryPage {
    pub(crate) fn new(chat_id: ChatId, _window: &mut Window, _cx: &mut Context<QiroApp>) -> Self {
        Self {
            chat_id,
            wait: PageWait::Idle,
            picker: None,
            picker_scroll: ScrollHandle::new(),
            archive_scroll: ScrollHandle::new(),
            archive_asked: Default::default(),
            thumbs_asked: Default::default(),
        }
    }
}
