//! The voice notes or songs of a chat around the track that plays, so the
//! player goes on past the part of the history that is loaded
//! (tdesktop `Media::Player::Instance` asks its shared-media slice).
#![deny(clippy::indexing_slicing)]

use super::fetch::Fetch;
use super::{HistoryMessage, PendingRequest, Session, history_message};
use crate::ids::{ChatId, MessageId};
use crate::telegram::envelope::ParsedMessage;

/// Asked again when fewer tracks than this follow or precede the current.
const NEAR_END: usize = 10;

#[derive(Debug)]
pub struct PlayerTracks {
    pub chat: ChatId,
    /// Voice notes, else songs.
    pub voice: bool,
    /// Oldest first.
    pub fetch: Fetch<Vec<HistoryMessage>>,
}

impl PlayerTracks {
    pub fn new(chat: ChatId, voice: bool) -> Self {
        Self {
            chat,
            voice,
            fetch: Fetch::default(),
        }
    }

    pub fn messages(&self) -> &[HistoryMessage] {
        self.fetch.data().map_or(&[], Vec::as_slice)
    }

    /// The list goes far enough around `current` both ways.
    fn covers(&self, current: MessageId) -> bool {
        let rows = self.messages();
        rows.iter()
            .position(|row| row.id == current)
            .is_some_and(|at| at >= NEAR_END && rows.len() - at > NEAR_END)
    }
}

impl Session {
    /// The slot to ask around `current` for: the held one when it is the
    /// same list, a fresh one otherwise. `None` with nothing to ask.
    pub(crate) fn player_tracks_to_ask(
        &mut self,
        chat: ChatId,
        voice: bool,
        current: MessageId,
    ) -> Option<&mut PlayerTracks> {
        let held = self.media.player_tracks.as_ref().filter(|tracks| {
            tracks.chat == chat
                && tracks.voice == voice
                && (tracks.fetch.is_loading()
                    || tracks.messages().iter().any(|row| row.id == current))
        });
        match held {
            Some(tracks) if tracks.fetch.is_loading() || tracks.covers(current) => return None,
            Some(_) => {}
            None => self.media.player_tracks = Some(PlayerTracks::new(chat, voice)),
        }
        self.media.player_tracks.as_mut()
    }

    /// `foundChatMessages` for the player's list: joined to what it holds.
    pub(crate) fn apply_player_tracks(
        &mut self,
        messages: Vec<ParsedMessage>,
        pending: &PendingRequest,
    ) {
        for message in &messages {
            self.remember_files(&message.files);
        }
        let Some(tracks) = self
            .media
            .player_tracks
            .as_mut()
            .filter(|tracks| Some(tracks.chat) == pending.chat_id)
        else {
            return;
        };
        let mut rows: std::collections::BTreeMap<i64, HistoryMessage> = tracks
            .messages()
            .iter()
            .map(|row| (row.id.0, row.clone()))
            .collect();
        rows.extend(
            messages
                .into_iter()
                .map(|message| (message.id.0, history_message(message, false))),
        );
        tracks
            .fetch
            .answered(Some(pending.id), rows.into_values().collect());
    }
}
