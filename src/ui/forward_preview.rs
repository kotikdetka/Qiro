//! What the forward bar says of its forward: the picture of its media and
//! the "from" and "what" lines of tdesktop's `ForwardPanel`
//! (`history/view/controls/history_view_forward_panel.cpp`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::*;
use qiro::share_box::forward_bar_lines;

/// The bar's pictures (`st::historyReplyPreview`).
const BAR_THUMB: f32 = 32.;

impl QiroApp {
    /// Who the forwarded messages are from and what they are: the sender
    /// line ("Sender names removed" when hidden) and the first message's
    /// preview, or the count when there are several.
    pub(super) fn forward_lines(&self) -> (String, String) {
        let Some(draft) = self.forward_draft() else {
            return (String::new(), String::new());
        };
        let Some(session) = self.session() else {
            return (String::new(), String::new());
        };
        let senders = session.forward_bar_senders(draft.from_chat_id, &draft.message_ids);
        let preview = draft
            .message_ids
            .first()
            .map(|id| session.forward_bar_preview(draft.from_chat_id, *id))
            .unwrap_or_default();
        forward_bar_lines(&senders, draft.count(), draft.send_copy, &preview)
    }

    /// The picture of a single forwarded message, left of the bar's lines;
    /// `None` for several, or for one without a picture (text, a file
    /// without a preview, a spoiler).
    pub(super) fn forward_bar_thumb(&self, cx: &App) -> Option<AnyElement> {
        let draft = self.forward_draft()?;
        let [id] = draft.message_ids.as_slice() else {
            return None;
        };
        self.message_thumb(draft.from_chat_id, *id, "forward-bar-thumb", BAR_THUMB, cx)
    }
}
