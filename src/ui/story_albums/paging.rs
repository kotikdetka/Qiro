//! The next page of the archive on the story page, asked for when it is scrolled near the end
//! (`ui/scroll_load.rs`). A page that comes back empty is not asked for
//! again on its own.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::scroll_load::{load_due, scrolled_near_end};
use qiro::state::RequestPurpose;
use qiro::story_page::story_page_op_label;

impl QiroApp {
    /// A page of `purpose` is on its way for the chat whose story page is
    /// open, read from that chat's own ops (another chat's page or a
    /// mutation never hides it).
    fn story_page_loading(&self, purpose: RequestPurpose) -> bool {
        let Some(chat) = self.stories.page.as_ref().map(|page| page.chat_id) else {
            return false;
        };
        self.session().is_some_and(|s| {
            s.stories
                .page_ops
                .loading(chat, story_page_op_label(purpose))
        })
    }

    pub(super) fn archived_loading(&self) -> bool {
        self.story_page_loading(RequestPurpose::GetChatArchivedStories)
    }

    pub(super) fn archived_loaded(&self) -> usize {
        let chat = self.stories.page.as_ref().map(|page| page.chat_id.0);
        chat.and_then(|chat| self.session()?.stories.archived_stories.get(&chat))
            .map_or(0, |archived| archived.story_ids.len())
    }

    /// The archive section is near its end: ask for the next page.
    pub(super) fn story_archive_more(&mut self, cx: &mut Context<Self>, scrolled: bool) {
        // Paging needs a live connection; a demo session has nothing to ask.
        if self.live.is_none() {
            return;
        }
        let loaded = self.archived_loaded();
        let Some(page) = self.stories.page.as_ref() else {
            return;
        };
        if page.view != AlbumView::Archive
            || !load_due(
                scrolled_near_end(&page.archive_scroll),
                self.picker_has_more(),
                self.archived_loading(),
            )
            || !page.archive_asked.allow(loaded, scrolled)
        {
            return;
        }
        self.load_more_archived_stories(cx);
    }
}
