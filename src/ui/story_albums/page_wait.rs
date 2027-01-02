//! What the story page does when the mutation it waits on is answered
//! (`PageWait`): a saved picker goes back to the profile. A refused, failed
//! or lost call changes nothing but the status line, so the ticked stories
//! survive.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::story_page::PageWait;
use qiro::ids::RequestId;
use qiro::story_page::{StoryPageOpState, StoryPageOps};

/// How the calls of one wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// All of them succeeded.
    Succeeded,
    /// One failed, or its op is gone (the page was left, the account went).
    Refused,
}

/// How `requests` ended in `ops`; `None` while at least one is still on its
/// way.
pub(super) fn answer(ops: &StoryPageOps, requests: &[RequestId]) -> Option<Answer> {
    let mut refused = false;
    for request in requests {
        match ops.get(*request).map(|op| &op.state) {
            Some(StoryPageOpState::Sending { .. } | StoryPageOpState::Checking { .. }) => {
                return None;
            }
            Some(StoryPageOpState::Succeeded { .. }) => {}
            Some(StoryPageOpState::Failed { .. }) | None => refused = true,
        }
    }
    Some(if refused {
        Answer::Refused
    } else {
        Answer::Succeeded
    })
}

impl QiroApp {
    /// Per frame: settle the page's wait once its calls are answered.
    /// main-only: the story page is the main window's overlay.
    pub(in crate::ui) fn story_page_upkeep(&mut self, cx: &mut Context<Self>) {
        let Some((page, session)) = self.stories.page.as_ref().zip(self.session()) else {
            return;
        };
        let requests = match &page.wait {
            PageWait::Idle => return,
            PageWait::SavingPicker { requests, .. }
            | PageWait::SavingPickerPartly { requests, .. } => requests,
        };
        // A call still out answers nothing: no redraw asks for the next frame.
        let Some(answered) = answer(&session.stories.page_ops, requests) else {
            return;
        };
        let Some(page) = self.stories.page.as_mut() else {
            return;
        };
        let wait = std::mem::replace(&mut page.wait, PageWait::Idle);
        // What the answer acts on is what asked: a picker the user has moved
        // on from is left as it is.
        let picking = page.picker.as_ref().map(|picker| picker.album);
        match wait {
            PageWait::SavingPicker { album_id, .. }
                if answered == Answer::Succeeded && picking == Some(album_id) =>
            {
                self.close_story_page(cx);
                return;
            }
            PageWait::SavingPickerPartly {
                album_id, added, ..
            } if answered == Answer::Succeeded && picking == Some(album_id) => {
                if let Some(picker) = page.picker.as_mut() {
                    picker.album_holds(&added);
                }
            }
            _ => {}
        }
        cx.notify();
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "page_wait_tests.rs"]
mod tests;
