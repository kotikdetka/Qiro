//! The custom emoji one message's row draws.
use super::viewer_caption_custom_emoji;
use crate::state::{HistoryMessage, Session};
use crate::telegram::envelope::{LinkPreviewKind, MessageContent, ReactionType};
use crate::text::TextEntityKind;

impl Session {
    /// Adds the ids in `message`'s text, buttons, reactions and sender's
    /// name to `ids`.
    pub(crate) fn note_message_custom_emoji(&self, message: &HistoryMessage, ids: &mut Vec<i64>) {
        if let Some(reactions) = message
            .interaction_info
            .as_ref()
            .and_then(|info| info.reactions.as_ref())
        {
            ids.extend(reactions.reactions.iter().filter_map(
                |reaction| match reaction.reaction_type {
                    ReactionType::CustomEmoji { custom_emoji_id } => Some(custom_emoji_id),
                    _ => None,
                },
            ));
        }
        if let MessageContent::Text(text) = &message.content {
            ids.extend(text.entities.iter().filter_map(|entity| match entity.kind {
                TextEntityKind::CustomEmoji { custom_emoji_id } => Some(custom_emoji_id),
                _ => None,
            }));
            if let Some(LinkPreviewKind::TextCompositionStyle { custom_emoji_id }) =
                text.link_preview.as_ref().map(|preview| &preview.kind)
                && *custom_emoji_id != 0
            {
                ids.push(*custom_emoji_id);
            }
        }
        // Captions and inline button icons draw theirs too.
        let caption = match &message.content {
            MessageContent::Photo(m) => &m.caption_entities[..],
            MessageContent::Video(m) => &m.caption_entities,
            MessageContent::Animation(m) => &m.caption_entities,
            MessageContent::Document(m) => &m.caption_entities,
            MessageContent::Audio(m) => &m.caption_entities,
            MessageContent::VoiceNote(m) => &m.caption_entities,
            _ => &[],
        };
        ids.extend(caption.iter().filter_map(|entity| match entity.kind {
            TextEntityKind::CustomEmoji { custom_emoji_id } => Some(custom_emoji_id),
            _ => None,
        }));
        if let Some(crate::telegram::envelope::ReplyMarkup::InlineKeyboard(keyboard)) =
            &message.reply_markup
        {
            ids.extend(
                keyboard
                    .rows
                    .iter()
                    .flatten()
                    .map(|button| button.icon_custom_emoji_id)
                    .filter(|id| *id != 0),
            );
        }
        // The custom emoji in the text of a poll's options.
        if let MessageContent::Poll(poll) = &message.content {
            for option in &poll.poll.options {
                ids.extend(
                    option
                        .entities
                        .iter()
                        .filter_map(|entity| match entity.kind {
                            TextEntityKind::CustomEmoji { custom_emoji_id } => {
                                Some(custom_emoji_id)
                            }
                            _ => None,
                        }),
                );
            }
        }
        ids.extend(viewer_caption_custom_emoji(&message.content));
        if let MessageContent::RichMessage(rich) = &message.content {
            ids.extend(crate::rich::rich_custom_emoji_ids(&rich.blocks));
        }
        // The status after a sender's name in a group.
        ids.extend(self.sender_status_id(message));
    }
}
