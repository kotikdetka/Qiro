//! The feed's sources: what each has loaded, and the list built from them
//! (`crate::channel_feed`).
use crate::channel_feed::{FeedPlan, FeedPost, Source, SourceStage, plan};
use crate::ids::{ChatId, MessageId, RequestId};
use crate::state::{Session, kept_text};
use crate::telegram::envelope::{MessageContent, ParsedMessage};

fn post_of(chat: ChatId, message: &ParsedMessage) -> FeedPost {
    // A covered or secret photo stays in its chat; its label stands for it.
    let shown = match &message.content {
        MessageContent::Photo(photo) => !photo.is_secret && !photo.has_spoiler,
        MessageContent::VoiceNote(_) => true,
        _ => false,
    };
    let text = match &message.content {
        MessageContent::Photo(photo) if shown || !photo.caption.is_empty() => photo.caption.clone(),
        MessageContent::Video(video) if !video.caption.is_empty() => video.caption.clone(),
        MessageContent::VoiceNote(note) => note.caption.clone(),
        other => kept_text(other),
    };
    FeedPost {
        chat,
        message: message.id.0,
        date: message.date,
        album: message.media_album_id,
        text,
        media: shown.then(|| message.content.clone()),
    }
}

impl Session {
    /// The channels of the chat list: the feed's sources when no category
    /// is picked.
    pub fn feed_channels(&self) -> Vec<ChatId> {
        self.ordered_chats()
            .into_iter()
            .filter(|chat| chat.is_channel())
            .map(|chat| chat.id)
            .collect()
    }

    /// The newest `limit` posts of `sources`, and which pages they wait for.
    pub fn feed_plan(&self, sources: &[ChatId], limit: usize) -> FeedPlan {
        let sources = sources
            .iter()
            .filter_map(|id| {
                let last = self.chats.get(&id.0)?.last.as_ref();
                let fetch = self.chat_list.feed.get(id);
                let held = fetch.and_then(|fetch| fetch.data());
                let mut posts: Vec<FeedPost> = held
                    .into_iter()
                    .flat_map(|held| &held.posts)
                    .map(|message| post_of(*id, message))
                    .collect();
                // The chat list knows the newest post before any page does,
                // and one that arrives while the feed is open.
                if let Some(last) = last
                    && !posts.iter().any(|post| post.message == last.message.id.0)
                {
                    posts.push(FeedPost {
                        chat: *id,
                        message: last.message.id.0,
                        date: last.message.date,
                        album: 0,
                        text: last.text.clone(),
                        media: None,
                    });
                }
                let stage = match fetch {
                    Some(fetch) if fetch.error().is_some() => SourceStage::Over,
                    _ if held.is_some_and(|held| held.ended) => SourceStage::Over,
                    _ => fetch
                        .and_then(|fetch| fetch.request())
                        .map_or(SourceStage::Open, SourceStage::Asked),
                };
                Some(Source {
                    chat: *id,
                    posts,
                    stage,
                })
            })
            .collect();
        plan(sources, limit)
    }

    /// Some of `sources` could not be loaded.
    pub fn feed_failed(&self, sources: &[ChatId]) -> bool {
        sources
            .iter()
            .filter_map(|id| self.chat_list.feed.get(id))
            .any(|fetch| fetch.error().is_some())
    }

    /// Where a source's next page starts: its oldest held post.
    pub(crate) fn feed_from(&self, chat: ChatId) -> MessageId {
        self.chat_list
            .feed
            .get(&chat)
            .and_then(|fetch| fetch.data())
            .and_then(|held| held.posts.last())
            .map_or(MessageId(0), |post| post.id)
    }

    /// A page arrived. One asked before the feed was refreshed lands
    /// nowhere.
    pub fn apply_feed_page(&mut self, chat: ChatId, request: RequestId, page: Vec<ParsedMessage>) {
        for message in &page {
            self.remember_files(&message.files);
        }
        let Some(source) = self.chat_list.feed.get_mut(&chat) else {
            return;
        };
        if source.waits_for(request) {
            let mut held = source.take_data().unwrap_or_default();
            held.add(page);
            *source = crate::state::fetch::Fetch::Ready(held);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{RequestPurpose, fetch::Fetch};

    fn message(id: i64) -> ParsedMessage {
        crate::telegram::envelope::parse_message(&serde_json::json!({
            "@type": "message", "id": id, "chat_id": 5, "date": id, "is_outgoing": false,
            "content": {"@type": "messageText",
                "text": {"@type": "formattedText", "text": "hi", "entities": []}}
        }))
        .unwrap()
    }

    #[test]
    fn a_voice_post_keeps_its_note_and_says_only_its_caption() {
        let voice = crate::telegram::envelope::parse_message(&serde_json::json!({
            "@type": "message", "id": 7, "chat_id": 5, "date": 7, "is_outgoing": false,
            "content": {"@type": "messageVoiceNote", "is_listened": false,
                "caption": {"@type": "formattedText", "text": "news", "entities": []},
                "voice_note": {"@type": "voiceNote", "duration": 4, "waveform": "",
                    "mime_type": "audio/ogg",
                    "voice": {"@type": "file", "id": 31, "size": 10, "expected_size": 10}}}
        }))
        .unwrap();
        let post = post_of(ChatId(5), &voice);
        assert_eq!(post.text, "news");
        assert!(matches!(post.media, Some(MessageContent::VoiceNote(note)) if note.duration == 4));
        assert!(post_of(ChatId(5), &message(1)).media.is_none());
    }

    #[test]
    fn a_page_is_added_once_and_only_by_the_request_that_asked() {
        let mut session = Session::new(
            crate::ids::AccountKey::primary(),
            std::sync::Arc::new(crate::diagnostics::MemorySink::default()),
        );
        let chat = ChatId(5);
        let old = session.request(RequestPurpose::GetFeedPage, Some(chat));
        let now = session.request(RequestPurpose::GetFeedPage, Some(chat));
        let source: &mut Fetch<_> = session.chat_list.feed.entry(chat).or_default();
        source.begin_with(now);
        session.apply_feed_page(chat, old, vec![message(9)]);
        assert_eq!(session.feed_from(chat), MessageId(0));
        session.apply_feed_page(chat, now, vec![message(3), message(2)]);
        assert_eq!(session.feed_from(chat), MessageId(2));

        // The oldest post alone comes back: the history ended.
        let next = session.request(RequestPurpose::GetFeedPage, Some(chat));
        if let Some(source) = session.chat_list.feed.get_mut(&chat) {
            source.begin_with(next);
        }
        session.apply_feed_page(chat, next, vec![message(2)]);
        let held = session.chat_list.feed.get(&chat).and_then(|f| f.data());
        assert!(held.is_some_and(|held| held.ended && held.posts.len() == 2));
    }
}
