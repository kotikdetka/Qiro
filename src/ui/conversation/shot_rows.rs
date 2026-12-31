//! The messages of a screenshot (`ui::message_shot`) as the history draws
//! them: every sender with a name and a photo, days between them, nothing to press.
#![deny(clippy::indexing_slicing)]

use super::chat_palette::{row_is_outgoing, with_palette};
use super::row_build::{RowBuild, RowSeed};
use super::row_chrome::ChromeInputs;
use super::*;
use qiro::bubble_layout::HistoryWidth;
use qiro::state::HistoryMessage;

impl QiroApp {
    /// `ids` of the chat, oldest first. `None` once none of them is loaded.
    pub(in crate::ui) fn shot_rows(
        &self,
        chat_id: ChatId,
        ids: &[MessageId],
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let session = self.session()?;
        let history = session.histories.get(&chat_id.0)?;
        let mut messages: Vec<HistoryMessage> = ids
            .iter()
            .filter_map(|id| history.messages.get(&id.0).cloned())
            .collect();
        if messages.is_empty() {
            return None;
        }
        messages.sort_by_key(|message| (message.date, message.id.0));
        for message in &mut messages {
            // Its own id: what the history keeps by message (where a row is
            // painted, what plays) stays with the row in the history.
            message.id = MessageId(message.id.0.saturating_neg());
            message.reply_markup = None;
        }
        let roots = self.media_display_roots();
        let chat = session.chats.get(&chat_id.0);
        let title = chat.map(|chat| chat.title.clone()).unwrap_or_default();
        let chrome = ChromeInputs {
            session: Some(session),
            chat,
            sender_name: &title,
            media_roots: &roots,
            wide: true,
            every_author: true,
        };
        let build = RowBuild {
            chrome: &chrome,
            epoch: 0,
            highlight: None,
            unread_anchor: None,
            is_secret: false,
        };
        let (rows, _) = self.build_rows(messages, RowSeed::default(), None, &build);
        let look = BubbleLook {
            wide: true,
            history: HistoryWidth::WIDE,
            ..self.bubble_look(cx)
        };
        let palette = self.history.palette.get();
        let mut column = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(self.density().message_gap));
        for (index, row) in rows.iter().enumerate() {
            // The picture does not start with a date.
            if let Some(label) = row.day_label().filter(|_| index > 0) {
                column = column.child(with_palette(palette, false, || {
                    crate::ui::chat_wide_ui::wide_column(true, day_separator(label, cx))
                }));
            }
            column = column.child(with_palette(palette, row_is_outgoing(row), || {
                self.render_history_row_body(
                    row,
                    crate::ui::history::CornerActions::Absent,
                    look,
                    cx,
                )
            }));
        }
        Some(column)
    }
}
