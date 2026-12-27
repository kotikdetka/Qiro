//! What the account may offer another person or TDLib right now: a date of
//! birth for a contact without one, a vote on a transcript.

use super::Session;
use crate::ids::{ChatId, ChatMessage};
use crate::telegram::envelope::{MessageContent, SpeechRecognition, effective_content};

impl Session {
    /// tdesktop `EditContactBox`: "Suggest Date of Birth" shows for a person
    /// with no birthday whose messages are free.
    pub fn can_suggest_birthday(&self, user_id: i64) -> bool {
        self.my_user_id != Some(user_id)
            && self
                .user(user_id)
                .is_some_and(|u| !u.is_bot && !u.is_deleted)
            && self
                .user_full_info(user_id)
                .is_some_and(|info| info.extras.birthdate.is_none())
            && self.paid_send_price(ChatId(user_id)) == 0
    }

    /// tdesktop `Menu::HasRateTranscribeItem`: the message carries a
    /// transcript nobody here rated yet.
    pub fn can_rate_transcription(&self, key: ChatMessage) -> bool {
        let Some(message) = self
            .histories
            .get(&key.chat.0)
            .and_then(|history| history.messages.get(&key.message.0))
        else {
            return false;
        };
        let transcript = match effective_content(&message.content, message.ephemeral.as_ref()) {
            MessageContent::VoiceNote(note) => &note.transcription,
            MessageContent::VideoNote(note) => &note.transcription,
            _ => return false,
        };
        matches!(transcript, Some(SpeechRecognition::Text { text }) if !text.is_empty())
            && !self.messages.rated_transcriptions.contains(&key)
            && !self.heard_on_device(key)
    }
}
