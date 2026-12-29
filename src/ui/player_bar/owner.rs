//! Whose the music is. The player outlives a switch of accounts, as
//! Telegram Desktop's does: a song from a chat goes on through the account
//! it was started on, whose client then runs in the background. File,
//! message and chat ids are per account, so what the player asks goes to
//! that account ([`Whose::Player`]), and a row of another account is never
//! the track in the player ([`QiroApp::player_is_here`]).

use super::super::app::QiroApp;
use super::super::playback_state::{PlaybackTick, PlaybackUi};
use super::lyrics_panel::LyricsPanel;
use crate::ui::music::is_cloud_message;
use gpui_kit::Context;
use qiro::connect::LiveConnect;
use qiro::ids::{AccountKey, ChatId};
use qiro::state::Session;

/// Whose files an action is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Whose {
    /// The account on screen.
    Screen,
    /// The account the player's tracks are of.
    Player,
}

impl PlaybackUi {
    /// What the next account's screen takes over: the track with its queue
    /// and places, not the clips, menus and sliders of the old rows.
    pub(in crate::ui) fn carried(self) -> Self {
        let mut player = self.player;
        player.sliders.clear();
        player.lyrics = LyricsPanel::Closed;
        Self {
            player,
            active: self.active,
            intent: self
                .intent
                .filter(|intent| intent.target.player_chat().is_some()),
            positions: self.positions,
            owner: self.owner,
            tick: PlaybackTick::Idle,
            ..Self::new()
        }
    }

    /// The track in the player, or parked for it, is of an account's chat
    /// or saved music, not SoundCloud's.
    fn holds_account_track(&self) -> bool {
        self.active
            .track()
            .is_some_and(|track| !is_cloud_message(track.id))
            || self
                .intent
                .as_ref()
                .is_some_and(|intent| intent.target.player_chat().is_some())
    }
}

impl QiroApp {
    /// The account in the background the player goes through.
    pub(in crate::ui) fn player_away(&self) -> Option<&AccountKey> {
        let owner = self.playback.owner.as_ref()?;
        (self.session().map(|session| &session.account) != Some(owner)).then_some(owner)
    }

    /// The player's chats and files are those of the account on screen.
    pub(in crate::ui) fn player_is_here(&self) -> bool {
        self.player_away().is_none()
    }

    pub(in crate::ui) fn session_of(&self, whose: Whose) -> Option<&Session> {
        match self.player_away() {
            Some(owner) if whose == Whose::Player => self
                .background
                .client(owner)?
                .live()
                .map(|live| &live.driver.session),
            _ => self.session(),
        }
    }

    pub(in crate::ui) fn client_of(&mut self, whose: Whose) -> Option<&mut LiveConnect> {
        match self.player_away().cloned() {
            Some(owner) if whose == Whose::Player => self.background.client_mut(&owner)?.live_mut(),
            _ => self.live.as_mut(),
        }
    }

    /// Where the player's files may lie.
    pub(in crate::ui) fn player_roots(&self) -> std::rc::Rc<[std::path::PathBuf]> {
        let Some(owner) = self.player_away() else {
            return self.media_display_roots();
        };
        self.background
            .client(owner)
            .and_then(|client| client.live())
            .map(|live| crate::ui::app::with_scratch_roots(live.driver.tdlib_media_roots()))
            .unwrap_or_default()
            .into()
    }

    /// The account on screen is leaving. For another account the player
    /// plays on; with `account` gone for good (a logout, a full disk)
    /// nothing is left to play through.
    pub(in crate::ui) fn player_outlives_screen(
        &mut self,
        account: Option<AccountKey>,
        cx: &mut Context<Self>,
    ) {
        match account {
            Some(account) => {
                if self.player_is_here() {
                    self.playback.owner = Some(account);
                }
            }
            None => self.close_player(cx),
        }
    }

    /// The new screen is up: the track carried over ticks on there.
    pub(in crate::ui) fn player_on_new_screen(&mut self, cx: &mut Context<Self>) {
        if self.active_playback_id().is_some() {
            self.spawn_playback_tick(cx);
        }
    }

    /// Everything of the account in the background leaves the player; a
    /// SoundCloud song, playing or waiting for a voice note, stays.
    fn part_with_owner(&mut self, cx: &mut Context<Self>) {
        let held = self
            .playback
            .player
            .held_song
            .take()
            .filter(|song| is_cloud_message(song.key.message));
        if self.playback.holds_account_track() {
            self.close_player(cx);
        }
        if let Some(live) = self.client_of(Whose::Player) {
            live.driver.session.set_history_holds([]);
        }
        let playback = &mut self.playback;
        playback.owner = None;
        playback.intent = None;
        playback
            .positions
            .retain(|key, _| is_cloud_message(key.message));
        playback.player.held_song = held;
        playback.player.found.clear();
        playback.player.fetched.clear();
        playback.player.run = None;
        playback.player.playlist = Default::default();
    }

    /// A press on a voice note or a song of the account on screen: from
    /// here the player is this account's.
    pub(in crate::ui) fn bring_player_here(&mut self, cx: &mut Context<Self>) {
        if !self.player_is_here() {
            self.part_with_owner(cx);
        }
    }

    /// After every pass over the updates: the account in the background may
    /// have deleted the track, landed its file, or gone.
    pub(in crate::ui) fn tend_player_away(&mut self, cx: &mut Context<Self>) {
        if self.player_is_here() {
            return;
        }
        if self.session_of(Whose::Player).is_none() {
            self.part_with_owner(cx);
            self.return_held_song(cx);
            return;
        }
        self.check_playing_track(cx);
        self.discard_stopped_media_playback(cx);
        self.resume_play_intent(cx);
    }

    /// The chats whose loaded history the player goes through.
    pub(in crate::ui) fn player_chats(&self) -> impl Iterator<Item = ChatId> + use<> {
        let parked = self
            .playback
            .intent
            .as_ref()
            .and_then(|intent| intent.target.player_chat());
        self.playback.active.chat().into_iter().chain(parked)
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "owner_tests.rs"]
mod tests;
