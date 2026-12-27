//! What the forward bar says of its forward: the picture of its media and
//! the "from" and "what" lines of tdesktop's `ForwardPanel`
//! (`history/view/controls/history_view_forward_panel.cpp`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::*;
use qiro::ids::ChatMessage;
use qiro::share_box::forward_bar_lines;

/// What the forward bar shows. The bar keeps it while it slides shut: the
/// draft is gone by then.
#[derive(Clone, PartialEq)]
pub(super) struct ForwardBarShown {
    pub(super) from: String,
    pub(super) text: String,
    pub(super) several: bool,
    /// The single message whose picture stands left of the lines.
    pictured: Option<ChatMessage>,
}

/// The bar's pictures (`st::historyReplyPreview`).
const BAR_THUMB: f32 = 32.;

impl QiroApp {
    /// The forward bar of the open chat, `None` where none stands.
    pub(super) fn forward_bar_shown(&self) -> Option<ForwardBarShown> {
        if !self.forward_bar_here() {
            return None;
        }
        let draft = self.forward_draft()?;
        let (from, text) = self.forward_lines();
        let pictured = match draft.message_ids.as_slice() {
            [id] => Some(ChatMessage::new(draft.from_chat_id, *id)),
            _ => None,
        };
        Some(ForwardBarShown {
            from,
            text,
            several: draft.count() > 1,
            pictured,
        })
    }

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
    pub(super) fn forward_bar_thumb(
        &self,
        shown: &ForwardBarShown,
        cx: &App,
    ) -> Option<AnyElement> {
        let of = shown.pictured?;
        self.message_thumb(of.chat, of.message, "forward-bar-thumb", BAR_THUMB, cx)
    }
}
