//! Copying message text with its formatting and custom emoji: other apps
//! get the plain text, a field of Qiro gets the message as it was written.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::composer_field::doc_content;
use gpui_kit::*;
use qiro::composer_doc::ComposerDoc;
use qiro::ids::{ChatId, MessageId};
use qiro::message_copy::{message_doc, selected_doc};
use qiro::state::{HistoryMessage, Translation};
use qiro::telegram::envelope::effective_content;
use qiro::text::TextEntity;

/// Puts `doc` on the clipboard.
pub(super) fn copy_doc(doc: &ComposerDoc, cx: &mut App) {
    cx.write_to_clipboard(doc_content(doc).clipboard_item());
}

/// Puts a text and its entities on the clipboard.
pub(super) fn copy_formatted(text: &str, entities: &[TextEntity], cx: &mut App) {
    copy_doc(&ComposerDoc::from_entities(text, entities), cx);
}

/// The text `message` copies.
pub(super) fn message_text_doc(message: &HistoryMessage) -> Option<ComposerDoc> {
    message_doc(effective_content(
        &message.content,
        message.ephemeral.as_ref(),
    ))
}

impl QiroApp {
    fn loaded_message(&self, chat: ChatId, id: MessageId) -> Option<&HistoryMessage> {
        self.session()?.histories.get(&chat.0)?.messages.get(&id.0)
    }

    /// The text of the first of `ids` that has one: an album's caption
    /// stands on one of its tiles.
    pub(super) fn group_text_doc(&self, chat: ChatId, ids: &[MessageId]) -> Option<ComposerDoc> {
        ids.iter()
            .find_map(|id| message_text_doc(self.loaded_message(chat, *id)?))
    }

    /// `selected`, a piece of the message's shown text, with what it carries
    /// there: in the original or in the translation the chat shows.
    pub(super) fn selected_text_doc(
        &self,
        chat: ChatId,
        id: MessageId,
        selected: &str,
        nth: usize,
    ) -> ComposerDoc {
        let original = self.loaded_message(chat, id).and_then(message_text_doc);
        let translated = self.session().and_then(|session| {
            let to = session.chat_translated_to(chat)?;
            match session.message_translation(chat, id, to)? {
                Translation::Done { text, entities } => {
                    Some(ComposerDoc::from_entities(text, entities))
                }
                _ => None,
            }
        });
        let docs: Vec<ComposerDoc> = translated.into_iter().chain(original).collect();
        selected_doc(&docs, selected, nth)
    }

    /// Qiro's "Copy with Date and Author": `[dd.MM.yyyy HH:mm] Author: text`.
    pub(super) fn doc_with_meta(
        &self,
        chat: ChatId,
        message: &HistoryMessage,
        doc: ComposerDoc,
    ) -> ComposerDoc {
        use qiro::telegram::envelope::MessageSender;
        let session = self.session();
        let title = |id: i64| Some(session?.chats.get(&id)?.title.clone());
        let author = match message.sender {
            Some(MessageSender::User { user_id }) => session
                .and_then(|s| s.users.get(&user_id))
                .map(|u| u.display_name()),
            Some(MessageSender::Chat { chat_id }) => title(chat_id),
            None => title(chat.0),
        }
        .unwrap_or_default();
        let sent = qiro::local_time::civil_local(i64::from(message.date));
        let mut out = ComposerDoc::plain(qiro::message_menu::copy_meta(&sent, &author));
        out.append(doc);
        out
    }
}
