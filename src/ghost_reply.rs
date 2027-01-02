//! Replies to messages Telegram no longer has (`kept_history`). The server
//! knows nothing to reply to, so the reply goes out as text: the author and
//! the deleted words in a quote, then the answer. A link on the author's
//! name says which message it was, and an app that kept that message shows
//! the quote as an ordinary reply again.
#![deny(clippy::indexing_slicing)]

use crate::composer::ComposerReplyTo;
use crate::ids::{ChatId, MessageId, UserId};
use crate::json_access::{JsonExt, set, set_path};
use crate::kept_history::{self, KeptCopy};
use crate::state::Session;
use crate::telegram::envelope::{
    MessageContent, MessageOrigin, MessageReplyTo, MessageSender, ReplyToMessage,
};
use crate::text::{TextEntity, TextEntityKind};
use serde_json::{Value, json};

/// `<marker><message>.<author>.<date>` after an author's profile link.
const MARKER: &str = "#moka-reply-v1=";
const PROFILES: [&str; 3] = ["https://t.me/", "tg://user?id=", "https://moka.wtf/"];
/// UTF-16 units of the deleted text that go into the quote.
const QUOTED_UNITS: usize = 1024;
/// TDLib ids carry the server's id above these bits (`MessageId::SERVER_ID_SHIFT`).
const SERVER_ID_SHIFT: u32 = 20;
const SUPERGROUPS_BELOW: i64 = -1_000_000_000_000;

/// The quote a reply to a deleted message goes out with.
pub struct GhostQuote {
    author: String,
    text: String,
    url: String,
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// A sender as the peer number the marker carries (tdesktop `PeerId::value`).
fn peer_value(sender: MessageSender) -> i64 {
    match sender {
        MessageSender::User { user_id } => user_id,
        MessageSender::Chat { chat_id } if chat_id < SUPERGROUPS_BELOW => {
            (2 << 48) | (SUPERGROUPS_BELOW - chat_id)
        }
        MessageSender::Chat { chat_id } => (1 << 48) | -chat_id,
    }
}

impl GhostQuote {
    /// The quote for `reply` when it answers a kept deleted message.
    pub fn of(session: &Session, reply: &ComposerReplyTo) -> Option<Self> {
        let (chat_id, message_id) = (reply.chat_id.0, reply.message_id.0);
        if !kept_history::is_ghost_reply(chat_id, message_id) {
            return None;
        }
        let copy = session.ghost_copy(reply.chat_id, reply.message_id)?;
        let sender = copy.sender?;
        let username = match sender {
            MessageSender::User { user_id } => {
                session.user(user_id).map(|user| user.username.as_str())
            }
            MessageSender::Chat { chat_id } => session
                .chat_usernames(ChatId(chat_id))
                .and_then(|names| names.active.first())
                .map(String::as_str),
        };
        let quoted = reply.quote.as_ref().map_or(&copy.text, |quote| &quote.text);
        Self::build(&copy, sender, username.unwrap_or_default(), quoted)
    }

    fn build(copy: &KeptCopy, sender: MessageSender, username: &str, quoted: &str) -> Option<Self> {
        let mut left = QUOTED_UNITS;
        let text: String = quoted
            .trim()
            .chars()
            .take_while(|ch| {
                let fits = ch.len_utf16() <= left;
                left = left.saturating_sub(ch.len_utf16());
                fits
            })
            .collect();
        let text = text.trim_end().to_string();
        let author = copy
            .sender_name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let message = copy.message_id >> SERVER_ID_SHIFT;
        (!text.is_empty() && !author.is_empty() && message > 0).then(|| Self {
            url: format!(
                "https://t.me/{username}{MARKER}{message}.{}.{}",
                peer_value(sender),
                copy.date
            ),
            author,
            text,
        })
    }

    /// UTF-16 units it adds to the message.
    pub fn units(&self) -> usize {
        units(&self.author) + units(&self.text) + 2
    }

    /// `json`, a built `sendMessage` with a text, with the quote before it.
    pub fn before(&self, json: String) -> String {
        let Ok(mut request) = serde_json::from_str::<Value>(&json) else {
            return json;
        };
        let formatted = request.at("input_message_content").at("text");
        let answer = formatted.at("text").as_str().unwrap_or_default();
        let text = format!("{}\n{}\n{answer}", self.author, self.text);
        let author = units(&self.author);
        let entity = |length: usize, kind: Value| json!({"@type": "textEntity", "offset": 0, "length": length, "type": kind});
        let mut entities = vec![
            entity(
                self.units() - 1,
                json!({"@type": "textEntityTypeBlockQuote"}),
            ),
            entity(author, json!({"@type": "textEntityTypeBold"})),
            entity(
                author,
                json!({"@type": "textEntityTypeTextUrl", "url": self.url}),
            ),
        ];
        for own in formatted.at("entities").as_array().into_iter().flatten() {
            let mut own = own.clone();
            let offset = own.at("offset").as_u64().unwrap_or(0) + self.units() as u64;
            set(&mut own, "offset", offset.into());
            entities.push(own);
        }
        let content = "input_message_content";
        set_path(&mut request, &[content, "text", "text"], text.into());
        set_path(
            &mut request,
            &[content, "text", "entities"],
            entities.into(),
        );
        // The marker's own link must not become a preview.
        if request.at(content).at("link_preview_options").is_null() {
            let off = json!({"@type": "linkPreviewOptions", "is_disabled": true});
            set_path(&mut request, &[content, "link_preview_options"], off);
        }
        request.to_string()
    }
}

/// Turns the quote at the start of a received text back into the reply it
/// stands for, when this app kept the message it names.
pub(crate) fn unpack(chat_id: ChatId, content: &mut MessageContent) -> Option<MessageReplyTo> {
    unpack_from(chat_id, content, || kept_history::deleted_in(chat_id.0))
}

fn unpack_from(
    chat_id: ChatId,
    content: &mut MessageContent,
    kept: impl FnOnce() -> Vec<KeptCopy>,
) -> Option<MessageReplyTo> {
    let MessageContent::Text(text) = content else {
        return None;
    };
    let at_start = |entity: &&TextEntity| entity.utf8_start == 0;
    let (link, marker) = text.entities.iter().filter(at_start).find_map(|entity| {
        let TextEntityKind::TextUrl { url } = &entity.kind else {
            return None;
        };
        let (profile, marker) = url.split_once(MARKER)?;
        PROFILES
            .iter()
            .any(|prefix| profile.starts_with(prefix))
            .then_some((entity.utf8_end, marker))
    })?;
    let block = text
        .entities
        .iter()
        .filter(at_start)
        .find(|entity| matches!(entity.kind, TextEntityKind::BlockQuote))?
        .utf8_end;
    let mut numbers = marker.split('.').map(str::parse::<i64>);
    let (Some(Ok(message)), Some(Ok(author)), Some(Ok(date)), None) = (
        numbers.next(),
        numbers.next(),
        numbers.next(),
        numbers.next(),
    ) else {
        return None;
    };
    let quoted = text.text.get(link..block)?.strip_prefix('\n')?.to_string();
    let answer = text.text.get(block..)?.strip_prefix('\n')?.to_string();
    if quoted.trim().is_empty() || answer.is_empty() {
        return None;
    }
    let squeezed = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let wanted = squeezed(&quoted);
    let found: Vec<KeptCopy> = kept()
        .into_iter()
        .filter(|copy| {
            i64::from(copy.date) == date
                && copy
                    .sender
                    .is_some_and(|sender| peer_value(sender) == author)
                && squeezed(&copy.text).contains(&wanted)
        })
        .collect();
    let exact = found
        .iter()
        .find(|copy| copy.message_id >> SERVER_ID_SHIFT == message);
    // Outside supergroups each side numbers the messages on its own.
    let copy = exact.or(match found.as_slice() {
        [only] if chat_id.0 >= SUPERGROUPS_BELOW => Some(only),
        _ => None,
    })?;
    let origin = copy.sender.map(|sender| match sender {
        MessageSender::User { user_id } => MessageOrigin::User {
            user_id: UserId(user_id),
        },
        MessageSender::Chat { chat_id } => MessageOrigin::Chat {
            chat_id: ChatId(chat_id),
            author_signature: String::new(),
        },
    });
    let reply = MessageReplyTo::Message(ReplyToMessage {
        chat_id,
        message_id: MessageId(copy.message_id),
        quote_text: None,
        quote_entities: Vec::new(),
        content_preview: Some(quoted),
        origin,
        origin_send_date: 0,
        content: None,
    });
    let cut = block + 1;
    text.entities.retain_mut(|entity| {
        entity.utf8_start = entity.utf8_start.saturating_sub(cut);
        entity.utf8_end = entity.utf8_end.saturating_sub(cut);
        entity.utf8_start < entity.utf8_end
    });
    text.text = answer;
    Some(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telegram::envelope::parse_content;

    fn kept() -> KeptCopy {
        KeptCopy {
            chat_id: 7,
            message_id: 41 << SERVER_ID_SHIFT,
            sender: Some(MessageSender::User { user_id: 21 }),
            sender_name: "Аня 🌿".into(),
            date: 1_790_000_000,
            text: "увидимся в 8\nу входа".into(),
            ..KeptCopy::default()
        }
    }

    fn sent(quoted: &str) -> Value {
        let copy = kept();
        let quote = GhostQuote::build(&copy, copy.sender.unwrap(), "anya", quoted).unwrap();
        let request = json!({"input_message_content": {"@type": "inputMessageText",
            "text": {"@type": "formattedText", "text": "да, буду", "entities": [
                {"@type": "textEntity", "offset": 4, "length": 4,
                 "type": {"@type": "textEntityTypeBold"}}]},
            "link_preview_options": null}});
        serde_json::from_str(&quote.before(request.to_string())).unwrap()
    }

    fn received(quoted: &str) -> MessageContent {
        let text = sent(quoted).at("input_message_content").at("text").clone();
        parse_content(Some(&json!({"@type": "messageText", "text": text}))).0
    }

    #[test]
    fn a_reply_to_a_deleted_message_travels_as_a_quote_and_reads_as_a_reply() {
        let request = sent("увидимся в 8\nу входа");
        let content = request.at("input_message_content");
        assert_eq!(
            content.at("text").at("text"),
            "Аня 🌿\nувидимся в 8\nу входа\nда, буду"
        );
        assert_eq!(content.at("link_preview_options").at("is_disabled"), true);
        assert_eq!(
            content
                .at("text")
                .at("entities")
                .nth(2)
                .at("type")
                .at("url"),
            "https://t.me/anya#moka-reply-v1=41.21.1790000000"
        );

        let mut content = received("увидимся в 8\nу входа");
        let reply = unpack_from(ChatId(7), &mut content, || vec![kept()]).unwrap();
        assert_eq!(reply.message_id(), MessageId(41 << SERVER_ID_SHIFT));
        assert_eq!(reply.quote_text(), &None);
        let MessageContent::Text(text) = &content else {
            panic!("a text")
        };
        assert_eq!(text.text, "да, буду");
        let [bold] = text.entities.as_slice() else {
            panic!("{:?}", text.entities)
        };
        assert_eq!(text.text.get(bold.utf8_start..bold.utf8_end), Some("буду"));
    }

    #[test]
    fn a_quote_of_a_message_not_kept_stays_a_quote() {
        let whole = received("у входа");
        let other = KeptCopy { date: 5, ..kept() };
        for copies in [vec![], vec![other]] {
            let mut content = whole.clone();
            assert!(unpack_from(ChatId(7), &mut content, || copies).is_none());
            assert_eq!(content, whole);
        }
    }
}
