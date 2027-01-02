//! The message an event concerns: what its media is and its text.
#![deny(clippy::indexing_slicing)]

use super::{LogBody, RichText};
use crate::lang::{Key, keys, tr};
use crate::telegram::envelope::{EventMessage, MessageContent};
use crate::text::{TextEntity, TextEntityKind};

/// The caption of media that can have one; `None` for anything else.
pub(crate) fn caption(content: &MessageContent) -> Option<(&str, &[TextEntity])> {
    use MessageContent as C;
    let (text, entities) = match content {
        C::Photo(media) => (&media.caption, &media.caption_entities),
        C::Video(media) => (&media.caption, &media.caption_entities),
        C::Animation(media) => (&media.caption, &media.caption_entities),
        C::Document(media) => (&media.caption, &media.caption_entities),
        C::VoiceNote(media) => (&media.caption, &media.caption_entities),
        C::Audio(media) => (&media.caption, &media.caption_entities),
        _ => return None,
    };
    Some((text, entities))
}

fn media_label(content: &MessageContent) -> String {
    use MessageContent as C;
    let named = |name: &str, or: Key| {
        if name.is_empty() {
            tr(or).to_owned()
        } else {
            name.to_owned()
        }
    };
    match content {
        C::Text(_) => String::new(),
        C::Photo(_) => tr(keys::IN_DLG_PHOTO).to_owned(),
        C::Video(_) => tr(keys::IN_DLG_VIDEO).to_owned(),
        C::Animation(_) => "GIF".to_owned(),
        C::VoiceNote(_) => tr(keys::IN_DLG_AUDIO).to_owned(),
        C::Document(file) => named(&file.file_name, keys::IN_DLG_FILE),
        C::Audio(audio) if !audio.title.is_empty() => audio.title.clone(),
        C::Audio(audio) => named(&audio.file_name, keys::IN_DLG_AUDIO_FILE),
        other => other.preview(),
    }
}

/// A message as the log shows it: what its media is, then its text.
pub(super) fn message_text(content: &MessageContent) -> RichText {
    if let MessageContent::Text(text) = content {
        return RichText {
            text: text.text.clone(),
            entities: text.entities.clone(),
        };
    }
    let label = media_label(content);
    let mut out = RichText::marked(label, vec![TextEntityKind::Bold]);
    if let Some((text, entities)) = caption(content).filter(|(text, _)| !text.is_empty()) {
        out.push_str("\n");
        out.push(&RichText {
            text: text.to_owned(),
            entities: entities.to_vec(),
        });
    }
    out
}

/// Which "edited" line fits and the message with its former text.
pub(super) fn edited_message(old: &EventMessage, new: &EventMessage) -> (Key, LogBody) {
    let text = |message: &EventMessage| match (&message.content, caption(&message.content)) {
        (MessageContent::Text(_), _) | (_, None) => message_text(&message.content),
        (_, Some((text, entities))) => RichText {
            text: text.to_owned(),
            entities: entities.to_vec(),
        },
    };
    let (before, after) = (text(old), text(new));
    let captioned = caption(&new.content).is_some();
    let media = old.files != new.files;
    let changed = before.text != after.text;
    let removed = changed && after.text.is_empty();
    let key = match (captioned, media, removed, changed) {
        (true, true, true, _) => keys::ADMIN_LOG_EDITED_MEDIA_AND_REMOVED_CAPTION,
        (true, true, false, true) => keys::ADMIN_LOG_EDITED_MEDIA_AND_CAPTION,
        (true, true, false, false) => keys::ADMIN_LOG_EDITED_MEDIA,
        (true, false, true, _) => keys::ADMIN_LOG_REMOVED_CAPTION,
        (true, false, false, true) => keys::ADMIN_LOG_EDITED_CAPTION,
        _ => keys::ADMIN_LOG_EDITED_MESSAGE,
    };
    let quote = (before != after).then(|| {
        let title = if captioned {
            keys::ADMIN_LOG_PREVIOUS_CAPTION
        } else {
            keys::ADMIN_LOG_PREVIOUS_MESSAGE
        };
        let former = if before.text.is_empty() {
            RichText::plain(tr(keys::ADMIN_LOG_EMPTY_TEXT))
        } else {
            before
        };
        (tr(title).to_owned(), former)
    });
    let body = LogBody {
        quote,
        ..LogBody::text(message_text(&new.content))
    };
    (key, body)
}
