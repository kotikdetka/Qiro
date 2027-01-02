//! Voice and round video messages recognized on this device (`crate::speech`): their text
//! shows where the server's transcript would. Kept in memory only.
#![deny(clippy::indexing_slicing)]

use super::{HistoryMessage, Session};
use crate::ids::{ChatId, ChatMessage, FileId};
use crate::lang::{keys, tr};
use crate::telegram::envelope::{MessageContent, SpeechRecognition};

/// Longer messages are left to the server.
pub const MAX_VOICE_SECS: f64 = 15. * 60.;
/// Texts kept at a time.
const KEEP: usize = 512;

/// The file of a voice or round video message without a transcript that
/// this device may listen to: sent, and not one that destroys itself. One
/// the server failed on counts.
fn untold(message: &HistoryMessage) -> Option<FileId> {
    let (file, duration, transcription) = match &message.content {
        MessageContent::VoiceNote(note) => (note.file_id, note.duration, &note.transcription),
        MessageContent::VideoNote(note) => (note.file_id, note.duration, &note.transcription),
        _ => return None,
    };
    let ours = f64::from(duration) <= MAX_VOICE_SECS
        && file.0 != 0
        && matches!(transcription, None | Some(SpeechRecognition::Error { .. }))
        && message.self_destruct.is_none()
        && message.ephemeral.is_none()
        && !message.pending();
    ours.then_some(file)
}

impl Session {
    /// The file of a voice message this device may recognize.
    pub fn voice_to_hear(&self, key: ChatMessage) -> Option<FileId> {
        untold(self.loaded_message(key.chat, key.message)?)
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
                    untold(message)?,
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

    /// Neither the server nor this device made it out: the message says so
    /// and offers to try again.
    pub fn device_gave_up(&mut self, key: ChatMessage) {
        let message = tr(keys::Q_CORE_TRANSCRIPTION_FAILED).to_string();
        self.set_transcription(key, Some(SpeechRecognition::Error { message }));
    }

    /// The transcript a voice or round video message shows.
    pub fn transcription(&self, key: ChatMessage) -> Option<&SpeechRecognition> {
        match &self.loaded_message(key.chat, key.message)?.content {
            MessageContent::VoiceNote(note) => note.transcription.as_ref(),
            MessageContent::VideoNote(note) => note.transcription.as_ref(),
            _ => None,
        }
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
            let shown = match &mut message.content {
                MessageContent::VoiceNote(note) => &mut note.transcription,
                MessageContent::VideoNote(note) => &mut note.transcription,
                _ => return,
            };
            // What the server answered meanwhile stays: its text always, its
            // error until this device has something better.
            let stays = match shown {
                Some(SpeechRecognition::Text { .. }) => true,
                Some(SpeechRecognition::Error { .. }) => to.is_none(),
                _ => false,
            };
            if !stays {
                *shown = to.clone();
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

    #[test]
    fn the_device_takes_over_what_the_server_failed_on() {
        let mut session = Session::new(
            AccountKey::primary(),
            std::sync::Arc::new(crate::diagnostics::MemorySink::default()),
        );
        let failed = serde_json::json!({"@type": "speechRecognitionResultError",
            "error": {"@type": "error", "code": 400, "message": "TRANSCRIPTION_FAILED"}});
        let message = crate::telegram::envelope::parse_message(&serde_json::json!({
            "@type": "message", "id": 7, "chat_id": 5, "date": 100, "is_outgoing": false,
            "content": {"@type": "messageVideoNote", "is_viewed": true, "is_secret": false,
                "video_note": {"@type": "videoNote", "duration": 4, "waveform": "", "length": 240,
                    "speech_recognition_result": failed,
                    "video": {"@type": "file", "id": 31, "size": 10, "expected_size": 10}}}
        }))
        .unwrap();
        let message = crate::state::session_chat_search::history_message(message, false);
        session
            .histories
            .entry(5)
            .or_default()
            .messages
            .insert(7, message);
        let key = ChatMessage::new(ChatId(5), MessageId(7));
        let error = |session: &Session| {
            matches!(
                session.transcription(key),
                Some(SpeechRecognition::Error { .. })
            )
        };
        assert!(error(&session) && session.voice_to_hear(key) == Some(FileId(31)));

        session.device_heard(key, None);
        assert!(error(&session), "the server's error stays");
        session.device_listens(key);
        assert!(!error(&session) && session.voice_to_hear(key).is_none());
        session.device_gave_up(key);
        assert!(error(&session));
        session.device_heard(key, Some("hello".into()));
        session.device_gave_up(key);
        assert!(!error(&session), "a text stays");
    }
}
