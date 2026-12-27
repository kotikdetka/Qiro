//! Voice messages recognized on this device (`crate::speech`): their text
//! shows where the server's transcript would. Kept in memory only.
#![deny(clippy::indexing_slicing)]

use super::{HistoryMessage, Session};
use crate::ids::{ChatId, ChatMessage, FileId};
use crate::telegram::envelope::{MessageContent, SpeechRecognition};

/// Longer messages are left to the server.
pub const MAX_VOICE_SECS: f64 = 15. * 60.;
/// Texts kept at a time.
const KEEP: usize = 512;

/// The file and length in seconds of a voice message without a transcript
/// that this device may listen to: sent, and not one that destroys itself.
fn untold(message: &HistoryMessage) -> Option<(FileId, i32)> {
    let MessageContent::VoiceNote(note) = &message.content else {
        return None;
    };
    let ours = f64::from(note.duration) <= MAX_VOICE_SECS
        && note.file_id.0 != 0
        && note.transcription.is_none()
        && message.self_destruct.is_none()
        && message.ephemeral.is_none()
        && !message.pending();
    ours.then_some((note.file_id, note.duration))
}

impl Session {
    /// The file of a voice message this device may recognize.
    pub fn voice_to_hear(&self, key: ChatMessage) -> Option<FileId> {
        Some(untold(self.loaded_message(key.chat, key.message)?)?.0)
    }

    /// The voice messages of `chat` sent since `since` (unix time) that
    /// have no text yet, newest first, with their files.
    pub fn new_voices(&self, chat: ChatId, since: i64) -> Vec<(ChatMessage, FileId)> {
        let topics = self.threads.topic_histories.iter();
        let topics = topics
            .filter(|((topic_chat, _), _)| *topic_chat == chat.0)
            .map(|(_, topic)| &topic.messages);
        let history = self.histories.get(&chat.0).map(|history| &history.messages);
        history
            .into_iter()
            .chain(topics)
            .flat_map(|messages| {
                messages
                    .values()
                    .rev()
                    .take_while(|message| i64::from(message.date) >= since)
            })
            .filter_map(|message| {
                Some((
                    ChatMessage::new(message.chat_id, message.id),
                    untold(message)?.0,
                ))
            })
            .collect()
    }

    /// This device listens to a voice message: its button shows the wait.
    pub fn device_listens(&mut self, key: ChatMessage) {
        self.set_transcription(
            key,
            Some(SpeechRecognition::Pending {
                partial_text: String::new(),
            }),
        );
    }

    /// It stopped listening: the text shows, or the button is back.
    pub fn device_heard(&mut self, key: ChatMessage, text: Option<String>) {
        if let Some(text) = &text {
            let texts = &mut self.messages.device_texts;
            texts.retain(|(kept, _)| *kept != key);
            texts.push_back((key, text.clone()));
            if texts.len() > KEEP {
                texts.pop_front();
            }
        }
        self.set_transcription(key, text.map(|text| SpeechRecognition::Text { text }));
    }

    /// Messages of `chat` loaded again come without the device's text: it
    /// is put back.
    pub fn restore_device_texts(&mut self, chat: ChatId) {
        let lost: Vec<_> = self
            .messages
            .device_texts
            .iter()
            .filter(|(key, _)| key.chat == chat && self.voice_to_hear(*key).is_some())
            .cloned()
            .collect();
        for (key, text) in lost {
            self.set_transcription(key, Some(SpeechRecognition::Text { text }));
        }
    }

    /// Whether the transcript a message shows was made by this device.
    pub(super) fn heard_on_device(&self, key: ChatMessage) -> bool {
        self.messages
            .device_texts
            .iter()
            .any(|(kept, _)| *kept == key)
    }

    fn set_transcription(&mut self, key: ChatMessage, to: Option<SpeechRecognition>) {
        self.edit_loaded_message(key.chat, key.message, |message| {
            if let MessageContent::VoiceNote(note) = &mut message.content
                // A transcript the server sent meanwhile stays.
                && !matches!(
                    note.transcription,
                    Some(SpeechRecognition::Text { .. } | SpeechRecognition::Error { .. })
                )
            {
                note.transcription = to.clone();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{AccountKey, MessageId};

    #[test]
    fn the_devices_text_shows_and_survives_a_reload() {
        let mut session = Session::new(
            AccountKey::primary(),
            std::sync::Arc::new(crate::diagnostics::MemorySink::default()),
        );
        let load = |session: &mut Session| {
            let message = crate::telegram::envelope::parse_message(&serde_json::json!({
                "@type": "message", "id": 7, "chat_id": 5, "date": 100, "is_outgoing": false,
                "content": {"@type": "messageVoiceNote", "is_listened": false,
                    "caption": {"@type": "formattedText", "text": "", "entities": []},
                    "voice_note": {"@type": "voiceNote", "duration": 4, "waveform": "",
                        "mime_type": "audio/ogg",
                        "voice": {"@type": "file", "id": 31, "size": 10, "expected_size": 10}}}
            }))
            .unwrap();
            let history = session.histories.entry(5).or_default();
            let message = crate::state::session_chat_search::history_message(message, false);
            history.messages.insert(7, message);
        };
        load(&mut session);
        let key = ChatMessage::new(ChatId(5), MessageId(7));
        assert_eq!(session.voice_to_hear(key), Some(FileId(31)));
        assert!(session.new_voices(ChatId(5), 101).is_empty());
        assert_eq!(session.new_voices(ChatId(5), 100), [(key, FileId(31))]);

        session.device_listens(key);
        session.device_heard(key, None);
        assert!(
            session.voice_to_hear(key).is_some(),
            "nothing heard: the button is back"
        );

        session.device_heard(key, Some("hello".into()));
        assert!(session.heard_on_device(key) && session.voice_to_hear(key).is_none());

        load(&mut session);
        assert!(session.voice_to_hear(key).is_some());
        session.restore_device_texts(ChatId(5));
        assert!(session.voice_to_hear(key).is_none());
    }
}
